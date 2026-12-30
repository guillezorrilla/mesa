//! Both RPCs use the same single-string wire shape as HealthCheckRequest.
use std::convert::Infallible;
use tonic::body::Body;
use tonic::codegen::{BoxFuture, BoxStream, Context, Poll, Service, http};
use tonic::server::{ClientStreamingService, Grpc, NamedService, StreamingService};
use tonic::{Request, Response, Status, Streaming};
use tonic_health::pb::HealthCheckRequest as Question;

#[derive(Clone)]
pub(super) struct Streams;

impl NamedService for Streams {
    const NAME: &'static str = "grpc.health.v1.Streams";
}

impl Service<http::Request<Body>> for Streams {
    type Response = http::Response<Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: http::Request<Body>) -> Self::Future {
        Box::pin(async move {
            let mut grpc = Grpc::new(tonic_prost::ProstCodec::<Question, Question>::new());
            Ok(match request.uri().path() {
                "/grpc.health.v1.Streams/Collect" => grpc.client_streaming(Streams, request).await,
                "/grpc.health.v1.Streams/Bidi" => grpc.streaming(Streams, request).await,
                _ => panic!("unexpected RPC"),
            })
        })
    }
}

async fn ordered(request: Request<Streaming<Question>>) -> Result<Vec<Question>, Status> {
    let mut stream = request.into_inner();
    let mut rows = Vec::new();
    for expected in ["dock", "away"] {
        let row = stream
            .message()
            .await?
            .ok_or_else(|| Status::invalid_argument("missing message"))?;
        assert_eq!(row.service, expected);
        rows.push(row);
    }
    // Neither service responds until the client half-closes.
    assert!(stream.message().await?.is_none());
    Ok(rows)
}

impl ClientStreamingService<Question> for Streams {
    type Response = Question;
    type Future = BoxFuture<Response<Question>, Status>;

    fn call(&mut self, request: Request<Streaming<Question>>) -> Self::Future {
        Box::pin(async move {
            let rows = ordered(request).await?;
            Ok(Response::new(Question {
                service: format!("{} messages", rows.len()),
            }))
        })
    }
}

impl StreamingService<Question> for Streams {
    type Response = Question;
    type ResponseStream = BoxStream<Question>;
    type Future = BoxFuture<Response<Self::ResponseStream>, Status>;

    fn call(&mut self, request: Request<Streaming<Question>>) -> Self::Future {
        Box::pin(async move {
            let rows = ordered(request).await?;
            let replies: BoxStream<Question> =
                Box::pin(tokio_stream::iter(rows.into_iter().map(Ok)));
            Ok(Response::new(replies))
        })
    }
}
