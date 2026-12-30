//! Anonymous MQTT 3.1.1. Subscribe before publishing, never replay after a disconnect.
use super::{Emit, Resolved, messages::Messages};
use rumqttc::{
    Client, Event, Incoming, MqttOptions, Outgoing, QoS, RecvTimeoutError, SubscribeReasonCode,
};
use serde_json::json;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

fn poll_wait(remaining: Duration, watch_input: bool, publishing: bool) -> Duration {
    // A short stdin poll can interrupt a flush after rumqttc has queued Publish.
    if watch_input && !publishing {
        remaining.min(Duration::from_millis(50))
    } else {
        remaining
    }
}

pub(super) fn send(
    request: Resolved<'_>,
    addr: SocketAddr,
    timeout: u64,
    topic: &str,
    expected: &str,
    follow: bool,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    const FAILED: &str = "MQTT connection failed. Check the broker and timeout.";
    if !matches!(request.url.path(), "" | "/")
        || request.url.query().is_some()
        || !request.headers.is_empty()
    {
        return Err("Use an anonymous MQTT broker without a path, query or headers.".into());
    }
    if topic.trim().is_empty() || topic.len() > 65535 || topic.contains(['#', '+', '\0']) {
        return Err("Enter one MQTT topic without wildcards.".into());
    }
    let id = crate::shared::state::uuid().ok_or(FAILED)?;
    let mut options = MqttOptions::new(id, addr.ip().to_string(), addr.port());
    options.set_max_packet_size(4 << 20, 2 << 20);
    let (client, mut connection) = Client::new(options, 4);
    client
        .try_subscribe(topic, QoS::AtMostOnce)
        .map_err(|_| FAILED)?;
    let mut subscribed = false;
    // A broker may deliver retained messages before SUBACK. They cannot confirm a publish.
    let publishing = !request.body.is_empty();
    let mut messages = Messages::new(request.body, expected, follow);
    let mut published = false;
    let mut pending = None;
    let deadline = Instant::now() + Duration::from_millis(timeout);
    while Instant::now() < deadline {
        if subscribed
            && pending.is_none()
            && let Some(text) = messages.next()?
        {
            client
                .try_publish(topic, QoS::AtMostOnce, false, text.as_bytes())
                .map_err(|_| FAILED)?;
            pending = Some(text);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let wait = poll_wait(remaining, subscribed && follow, pending.is_some());
        let event = match connection.recv_timeout(wait) {
            Ok(Ok(event)) => event,
            Err(RecvTimeoutError::Timeout) => continue,
            _ => return Err(FAILED.into()),
        };
        match event {
            Event::Incoming(Incoming::SubAck(ack)) => {
                if !matches!(&ack.return_codes[..], [SubscribeReasonCode::Success(_)]) {
                    return Err("The broker refused the MQTT subscription.".into());
                }
                subscribed = true;
                emit(json!({"type":"connected"}))?;
            }
            Event::Outgoing(Outgoing::Publish(_)) => {
                messages.record("Sent", &pending.take().ok_or(FAILED)?, emit)?;
                published = true;
            }
            Event::Incoming(Incoming::Publish(packet)) => {
                if packet.topic != topic {
                    return Err("The broker sent an unexpected MQTT topic.".into());
                }
                let text = std::str::from_utf8(&packet.payload)
                    .map_err(|_| "Expected a UTF-8 MQTT message.")?;
                messages.record("Received", text, emit)?;
                if !follow && (!publishing || (published && !packet.retain)) {
                    return Ok(());
                }
            }
            _ => {}
        }
    }
    Err("MQTT session timed out.".into())
}

#[test]
fn pending_publish_keeps_the_request_deadline_during_follow() {
    let remaining = Duration::from_secs(3);
    assert_eq!(poll_wait(remaining, true, true), remaining);
    assert_eq!(poll_wait(remaining, true, false), Duration::from_millis(50));
    let short = Duration::from_millis(9);
    assert_eq!(poll_wait(short, true, false), short);
}
