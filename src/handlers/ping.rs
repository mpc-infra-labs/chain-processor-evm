use tonic::{Request, Response, Status};

use crate::proto::{PingRequest, PingResponse};

pub async fn handle(request: Request<PingRequest>) -> Result<Response<PingResponse>, Status> {
    println!("Received ping request: {:?}", request);
    let reply = PingResponse {
        message: "pong from chain-processor".to_string(),
    };
    Ok(Response::new(reply))
}
