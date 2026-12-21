// Private call into the ordinary handlers. No server, listener or config route.
#[cfg(carmilla_peer)]
pub(crate) fn exercise(params: Arc<ProcessingParameters>, command: WsCommand) {
    let status = crate::StatusStructs::default();
    let data = ServerData {
        active_config: Default::default(),
        previous_config: Default::default(),
        active_config_path: Default::default(),
        command_sender: crate::config::admission::channel(None).0,
        capture_status: status.capture,
        playback_status: status.playback,
        processing_params: params,
        processing_status: status.status,
        state_change_notify: crossbeam_channel::bounded(1).0,
        state_file_path: None,
        unsaved_state_change: Default::default(),
    };
    let now = Instant::now();
    let mut local = LocalData {
        last_cap_rms_time: now,
        last_cap_peak_time: now,
        last_pb_rms_time: now,
        last_pb_peak_time: now,
    };
    assert!(matches!(
        handle_command(command, &data, &mut local),
        Some(
            WsReply::SetMute {
                result: WsResult::Ok
            } | WsReply::ToggleMute {
                result: WsResult::Ok,
                ..
            } | WsReply::SetFaderMute {
                result: WsResult::Ok
            } | WsReply::ToggleFaderMute {
                result: WsResult::Ok,
                ..
            } | WsReply::SetVolume {
                result: WsResult::Ok
            } | WsReply::SetFaderVolume {
                result: WsResult::Ok
            }
        )
    ));
}
