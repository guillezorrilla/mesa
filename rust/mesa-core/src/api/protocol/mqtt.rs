//! MQTT 3.1.1, anonymous or with a login. Subscribe before publishing, never replay after a disconnect.
use super::{Emit, Resolved, messages::Messages, peer::Peer};
use rumqttc::{
    Client, Event, Incoming, MqttOptions, Outgoing, QoS, RecvTimeoutError, SubscribeReasonCode,
    TlsConfiguration, Transport,
};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn poll_wait(remaining: Duration, watch_input: bool, publishing: bool) -> Duration {
    // A short stdin poll can interrupt a flush after rumqttc has queued Publish.
    if watch_input && !publishing {
        remaining.min(Duration::from_millis(50))
    } else {
        remaining
    }
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    topic: String,
    expected: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    qos: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retain: Option<bool>,
}

pub(super) fn send(
    request: Resolved<'_>,
    peer: &Peer<'_>,
    timeout: u64,
    config: &Config,
    follow: bool,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    const FAILED: &str = "MQTT connection failed. Check the broker and timeout.";

    let topic = config.topic.as_str();
    let qos = match config.qos.unwrap_or(0) {
        0 => QoS::AtMostOnce,
        1 => QoS::AtLeastOnce,
        2 => QoS::ExactlyOnce,
        _ => return Err("Choose MQTT QoS 0, 1 or 2.".into()),
    };
    let retain = config.retain.unwrap_or(false);
    if topic.trim().is_empty() || topic.len() > 65535 || topic.contains(['#', '+', '\0']) {
        return Err("Enter one MQTT topic without wildcards.".into());
    }
    let id = crate::shared::state::uuid().ok_or(FAILED)?;
    let mut options = MqttOptions::new(id, &peer.host, peer.port);
    if let Some((user, password)) = peer.login {
        options.set_credentials(user, password);
    }
    if peer.tls {
        let config = TlsConfiguration::Rustls(Arc::new(peer.config()?));
        options.set_transport(Transport::tls_with_config(config));
    }
    options.set_max_packet_size(4 << 20, 2 << 20);
    let (client, mut connection) = Client::new(options, 4);
    client.try_subscribe(topic, qos).map_err(|_| FAILED)?;
    let mut subscribed = false;
    // A broker may deliver retained messages before SUBACK. They cannot confirm a publish.
    let publishing = !request.body.is_empty();
    let mut messages = Messages::new(request.body, &config.expected, follow);
    let mut published = false;
    let mut pending = None;
    let mut awaiting = None;
    let mut received = false;
    let deadline = Instant::now() + Duration::from_millis(timeout);
    while Instant::now() < deadline {
        if subscribed
            && pending.is_none()
            && awaiting.is_none()
            && let Some(text) = messages.next()?
        {
            messages.check(text.len())?;
            if retain && text.is_empty() {
                return Err("A retained message cannot be empty.".into());
            }
            client
                .try_publish(topic, qos, retain, text.as_bytes())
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
                emit(
                    json!({"type":"connected","pendingAck":publishing && config.qos.unwrap_or(0) > 0}),
                )?;
            }
            Event::Outgoing(Outgoing::Publish(id)) => {
                let text = pending.take().ok_or(FAILED)?;
                let sequence = messages.record("Sent", &text, &mut |mut event| {
                    event["qos"] = json!(config.qos.unwrap_or(0));
                    event["retained"] = json!(retain);
                    emit(event)
                })?;
                published = true;
                awaiting = (id != 0).then_some((id, sequence));
            }
            // QoS 1 ends with PUBACK, QoS 2 with PUBCOMP.
            Event::Incoming(
                Incoming::PubAck(rumqttc::PubAck { pkid })
                | Incoming::PubComp(rumqttc::PubComp { pkid }),
            ) => {
                let (id, sequence) = awaiting.take().ok_or(FAILED)?;
                if id != pkid {
                    return Err(FAILED.into());
                }
                emit(json!({"type":"puback","messageSequence":sequence}))?;
            }
            Event::Incoming(Incoming::Publish(packet)) => {
                if packet.topic != topic {
                    return Err("The broker sent an unexpected MQTT topic.".into());
                }
                let text = std::str::from_utf8(&packet.payload)
                    .map_err(|_| "Expected a UTF-8 MQTT message.")?;
                messages.record("Received", text, &mut |mut event| {
                    event["retained"] = json!(packet.retain);
                    event["qos"] = json!(packet.qos as u8);
                    emit(event)
                })?;
                received |= !publishing || (published && !packet.retain);
            }
            _ => {}
        }
        if subscribed && !follow && received && awaiting.is_none() {
            return Ok(());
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
