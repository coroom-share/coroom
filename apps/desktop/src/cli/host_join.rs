use super::*;

pub(crate) fn host(args: &HostArgs) -> ExitCode {
    let mut options = match args.options() {
        Ok(options) => options,
        Err(err) => {
            eprintln!("error: {err}\n\nTry `coroom host --help` to see the options.");
            return ExitCode::from(2);
        }
    };
    options.share.restore_token = coroom_desktop::portal::saved_restore_token(options.share.kind);
    let (identity, place) = match load_identity(options.net.data_dir.as_deref(), args.headless) {
        Ok(found) => found,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!(
        "Host: source {}, {}×{} at {} fps, automatic bitrate; audio: {}{}; identity in {place}.",
        options.source.label(),
        options.video.width,
        options.video.height,
        options.video.fps,
        options.audio.game,
        if options.audio.voice {
            ", with voice"
        } else {
            ""
        }
    );
    let mut session = match start_host(identity, &options) {
        Ok(session) => session,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };
    let (joined_tx, joined) = std::sync::mpsc::channel();
    let printer = print_events_forwarding(&session, args.json, Some(joined_tx));
    eprintln!("{CONSOLE_HELP}");
    let account = options.net.session();
    let resolve = |name: &str| -> Result<u64, String> {
        match &account {
            Ok(session) => account::friend_id(session, name),
            Err(_) => Err("invitations need an account (`coroom login`)".to_owned()),
        }
    };
    run_host_console(
        &mut session,
        &stdin_lines(),
        &joined,
        options.auto_allow,
        &options.invites,
        &resolve,
    );
    let reason = session.end_reason();
    let guests = session.guests();
    let room = session.room_code();
    session.close();
    let _ = printer.join();
    let summary = session.summary();
    if args.json {
        let guests: Vec<serde_json::Value> = guests
            .iter()
            .map(|guest| {
                serde_json::json!({
                    "guest": guest.guest.0,
                    "fingerprint": guest.fingerprint,
                    "safety_number": guest.safety_number.to_string(),
                    "path": guest.path.map(|path| path.to_string()),
                    "rtt_ms": guest.rtt_ms,
                    "target_kbps": guest.target_kbps,
                    "permissions": coroom_session::remote::permissions_label(&guest.permissions),
                    "input": guest.input,
                })
            })
            .collect();
        let report = serde_json::json!({
            "room": room,
            "guests": guests,
            "latency": summary,
        });
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("error: could not serialize the summary: {err}"),
        }
    } else {
        println!("{summary}");
    }
    end_code(reason)
}

pub(crate) fn join(args: &JoinArgs) -> ExitCode {
    let mut options = args.options();
    let (identity, place) = match load_identity(options.net.data_dir.as_deref(), args.headless) {
        Ok(found) => found,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };
    if options.code.is_empty() {
        match wait_for_invitation(&identity, &options.net, options.first_invitation) {
            Ok(code) => options.code = code,
            Err(err) => {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
        }
    }
    let mode = if args.headless {
        "no window"
    } else {
        "with a window"
    };
    eprintln!(
        "Guest ({mode}): room {}; identity in {place}.",
        options.code
    );
    let ended = if args.headless {
        run_join_headless(identity, &options, args.json, |session| {
            run_join_console(session, &stdin_lines())
        })
    } else {
        windowed(Launch::Join {
            identity: Box::new(identity),
            options: Box::new(options),
        })
    };
    report_end(ended, args.json)
}
