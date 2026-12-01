use super::*;

pub(crate) type CursorSeen = (Option<(i32, i32)>, Option<u64>, usize);

pub(crate) struct CursorSink(Arc<Mutex<Vec<CursorSeen>>>);

impl FrameSink for CursorSink {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
        let mut seen = self.0.lock().unwrap_or_else(|p| p.into_inner());
        seen.push((
            frame.cursor.map(|cursor| (cursor.x, cursor.y)),
            frame.cursor_shape.as_ref().map(|shape| shape.shape_id),
            frame.cursor_shape.map_or(0, |shape| shape.rgba.len()),
        ));
        Ok(())
    }
}

#[test]
pub(crate) fn g_the_cursor_shape_travels_with_the_session() {
    let _serial = serial();
    let server = TestServer::start();
    let host = host(server.config());
    let code = room_code(&host);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let guest = guest_with(
        server.config(),
        &code,
        Some(60),
        DecoderSet::openh264(),
        Box::new(CursorSink(Arc::clone(&seen))),
    );
    let (summary, _guest, _host) = finish(guest, host);
    let seen = seen.lock().unwrap_or_else(|p| p.into_inner());
    let shape = coroom_session::capture::synthetic::cursor_shape();
    let with_shape: Vec<_> = seen
        .iter()
        .filter(|(_, id, _)| *id == Some(shape.shape_id))
        .collect();
    println!(
        "{} of {} frames with the cursor shape",
        with_shape.len(),
        seen.len()
    );
    assert!(with_shape.len() * 10 >= seen.len() * 9, "{summary}");
    assert!(
        with_shape
            .iter()
            .all(|(_, _, len)| *len == shape.rgba.len())
    );
    let positions: std::collections::BTreeSet<_> = seen
        .iter()
        .filter_map(|(position, _, _)| *position)
        .collect();
    assert!(positions.len() > 10, "the cursor moves: {positions:?}");
    drop(server);
}
