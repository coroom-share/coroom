use crate::apps::PlayingApp;

pub(crate) fn group(
    streams: impl IntoIterator<Item = (String, String, String)>,
) -> Vec<PlayingApp> {
    let mut apps: Vec<PlayingApp> = Vec::new();
    for (key, name, stream) in streams {
        let app = PlayingApp::new(&key, &name, Vec::new());
        if app.key.is_empty() {
            continue;
        }
        match apps.iter_mut().find(|known| known.key == app.key) {
            Some(known) => {
                if !known.streams.contains(&stream) {
                    known.streams.push(stream);
                }
            }
            None => apps.push(PlayingApp {
                streams: vec![stream],
                ..app
            }),
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}
