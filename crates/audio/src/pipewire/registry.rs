use std::cell::RefCell;
use std::rc::Rc;

use pipewire as pw;

use super::CONNECT_TIMEOUT;
use super::stream::{backend, no_daemon};
use crate::AudioError;

#[derive(Debug, Clone, Default)]
pub(super) struct Node {
    pub(super) class: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) app: String,
    pub(super) binary: String,
    pub(super) pid: String,
    pub(super) serial: String,
}

pub(super) fn enumerate() -> Result<Vec<Node>, AudioError> {
    Ok(enumerate_with_defaults()?.0)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Defaults {
    pub(super) sink: Option<String>,
    pub(super) source: Option<String>,
}

pub(super) fn default_name(value: &str) -> Option<String> {
    let (_, rest) = value.split_once("\"name\"")?;
    let (_, rest) = rest.split_once('"')?;
    let (name, _) = rest.split_once('"')?;
    (!name.is_empty()).then(|| name.to_owned())
}

pub(super) fn enumerate_with_defaults() -> Result<(Vec<Node>, Defaults), AudioError> {
    pw::init();
    let main_loop = pw::main_loop::MainLoopRc::new(None).map_err(no_daemon)?;
    let context = pw::context::ContextRc::new(&main_loop, None).map_err(no_daemon)?;
    let core = context.connect_rc(None).map_err(no_daemon)?;
    let registry = core.get_registry_rc().map_err(backend)?;
    let nodes = Rc::new(RefCell::new(Vec::new()));
    let found = Rc::clone(&nodes);
    let defaults = Rc::new(RefCell::new(Defaults::default()));
    let bound: Rc<RefCell<Vec<(pw::metadata::Metadata, pw::metadata::MetadataListener)>>> =
        Rc::new(RefCell::new(Vec::new()));
    let binder = registry.clone();
    let keep = Rc::clone(&bound);
    let seen = Rc::clone(&defaults);
    let _registry = registry
        .add_listener_local()
        .global(move |global| {
            if global.type_ == pw::types::ObjectType::Metadata {
                let named_default = global
                    .props
                    .and_then(|props| props.get("metadata.name"))
                    .is_some_and(|name| name == "default");
                if !named_default {
                    return;
                }
                let Ok(metadata) = binder.bind::<pw::metadata::Metadata, _>(global) else {
                    return;
                };
                let seen = Rc::clone(&seen);
                let listener = metadata
                    .add_listener_local()
                    .property(move |_, key, _, value| {
                        let name = value.and_then(default_name);
                        let mut defaults = seen.borrow_mut();
                        match key {
                            Some("default.audio.sink") => defaults.sink = name,
                            Some("default.audio.source") => defaults.source = name,
                            _ => {}
                        }
                        0
                    })
                    .register();
                keep.borrow_mut().push((metadata, listener));
                return;
            }
            if global.type_ != pw::types::ObjectType::Node {
                return;
            }
            let Some(props) = global.props else {
                return;
            };
            let get = |key: &str| props.get(key).unwrap_or_default().to_owned();
            let class = get("media.class");
            if !class.contains("Audio") {
                return;
            }
            found.borrow_mut().push(Node {
                class,
                name: get("node.name"),
                description: get("node.description"),
                app: get("application.name"),
                binary: get("application.process.binary"),
                pid: get("application.process.id"),
                serial: get("object.serial"),
            });
        })
        .register();
    let pending = core.sync(0).map_err(backend)?;
    let done_loop = main_loop.clone();
    let second = Rc::new(RefCell::new(None));
    let syncer = core.clone();
    let _core = core
        .add_listener_local()
        .done(move |id, seq| {
            if id != pw::core::PW_ID_CORE {
                return;
            }
            if seq == pending {
                match syncer.sync(0) {
                    Ok(next) => *second.borrow_mut() = Some(next),
                    Err(_) => done_loop.quit(),
                }
            } else if *second.borrow() == Some(seq) {
                done_loop.quit();
            }
        })
        .register();
    let timeout_loop = main_loop.clone();
    let timer = main_loop.loop_().add_timer(move |_| timeout_loop.quit());
    let _ = timer.update_timer(Some(CONNECT_TIMEOUT), None);
    main_loop.run();
    let out = nodes.borrow().clone();
    let defaults = defaults.borrow().clone();
    bound.borrow_mut().clear();
    Ok((out, defaults))
}
