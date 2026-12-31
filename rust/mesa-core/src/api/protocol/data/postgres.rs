//! One statement in one transaction. The server refuses a write in a read-only one.
use super::{Ask, Rows, tables};
use crate::api::{protocol::peer::Peer, transport::TLS};
use serde_json::{Value, json};
use tokio_postgres::{Client, Config, NoTls, SimpleQueryMessage, error::SqlState};
use tokio_postgres_rustls::MakeRustlsConnect;
use tokio_stream::StreamExt;
use url::Url;

fn refused(error: tokio_postgres::Error) -> String {
    let Some(said) = error.as_db_error() else {
        return "The PostgreSQL connection failed. Check the server before running a change again."
            .into();
    };
    match *said.code() {
        SqlState::READ_ONLY_SQL_TRANSACTION => {
            "This request is read-only. Nothing was changed.".into()
        }
        SqlState::QUERY_CANCELED => "Request timed out.".into(),
        SqlState::INVALID_PASSWORD | SqlState::INVALID_AUTHORIZATION_SPECIFICATION => {
            "PostgreSQL refused this sign-in.".into()
        }
        _ => format!("PostgreSQL {}: {}", said.code().code(), said.message()),
    }
}

pub(super) fn ask(url: &Url, peer: &Peer<'_>, ask: &Ask<'_>) -> Result<Value, String> {
    let database = url.path().trim_start_matches('/');
    if database.is_empty()
        || database.contains(['/', '%'])
        || url.query().is_some_and(|q| q != "sslmode=require")
    {
        return Err("Use postgres://host:5432/database, with sslmode=require at most.".into());
    }
    let (user, password) = peer.login.unwrap_or(("postgres", ""));
    let mut config = Config::new();
    config
        .host(&peer.host)
        .port(peer.port)
        .dbname(database)
        .user(user)
        .password(password)
        .application_name("mesa")
        .connect_timeout(ask.timeout)
        .options(format!("-c statement_timeout={}", ask.timeout.as_millis()))
        .ssl_mode(if peer.tls {
            tokio_postgres::config::SslMode::Require
        } else {
            tokio_postgres::config::SslMode::Disable
        });
    let run = async {
        let client = if peer.tls {
            let tls = MakeRustlsConnect::new(peer.config()?);
            let (client, connection) = config.connect(tls).await.map_err(|e| {
                if e.as_db_error().is_some() {
                    refused(e)
                } else {
                    TLS.into()
                }
            })?;
            tokio::spawn(connection);
            client
        } else {
            let (client, connection) = config.connect(NoTls).await.map_err(refused)?;
            tokio::spawn(connection);
            client
        };
        read(&client, ask).await
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start the client.")?
        .block_on(async {
            tokio::time::timeout(ask.timeout, run)
                .await
                .map_err(|_| "Request timed out. A change may have been made.")?
        })
}

async fn read(client: &Client, ask: &Ask<'_>) -> Result<Value, String> {
    if ask.describe {
        let found = client
            .simple_query(
                "SELECT table_schema || '.' || table_name, column_name, data_type \
                 FROM information_schema.columns \
                 WHERE table_schema NOT IN ('pg_catalog', 'information_schema') \
                 ORDER BY table_schema, table_name, ordinal_position LIMIT 5000",
            )
            .await
            .map_err(refused)?;
        return Ok(tables(found.iter().filter_map(|m| match m {
            SimpleQueryMessage::Row(row) => {
                Some([0, 1, 2].map(|i| row.get(i).unwrap_or_default().to_owned()))
            }
            _ => None,
        })));
    }
    // The first query fixes the mode: the server lets no later statement turn a read-only
    // transaction into a writing one. Preparing takes one statement only, so none can end it first.
    let begin = if ask.write {
        "BEGIN READ WRITE; SELECT 1"
    } else {
        "BEGIN READ ONLY; SELECT 1"
    };
    client.batch_execute(begin).await.map_err(refused)?;
    let prepared = client.prepare(ask.sql).await.map_err(refused)?;
    let columns = prepared.columns().iter().map(|c| c.name().into()).collect();
    let mut rows = Rows::new(columns, ask.limit);
    let mut changed = None;
    let messages = client.simple_query_raw(ask.sql).await.map_err(refused)?;
    let mut messages = std::pin::pin!(messages);
    while let Some(message) = messages.next().await {
        match message.map_err(refused)? {
            SimpleQueryMessage::Row(row) => {
                let cells = (0..row.len()).map(|i| json!(row.get(i)));
                if !rows.push(cells.collect()) && !ask.write {
                    // Leaving closes the connection, which ends the transaction and the reading.
                    return Ok(rows.event(None));
                }
            }
            // A statement that returns rows shows them. Its count is not only of changes.
            SimpleQueryMessage::CommandComplete(count)
                if ask.write && prepared.columns().is_empty() =>
            {
                changed = Some(count);
            }
            _ => {}
        }
    }
    let end = if ask.write { "COMMIT" } else { "ROLLBACK" };
    client.batch_execute(end).await.map_err(refused)?;
    Ok(rows.event(changed))
}
