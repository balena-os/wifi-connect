use std::error::Error as StdError;
use std::fmt;
use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::mpsc::{Receiver, Sender};

use iron::mime::{Mime, SubLevel, TopLevel};
use iron::modifiers::Redirect;
use iron::prelude::*;
use iron::{
    headers, status, typemap, AfterMiddleware, Iron, IronError, IronResult, Request, Response, Url,
};
use iron_cors::CorsMiddleware;
use mount::Mount;
use path::PathBuf;
use persistent::Write;
use router::Router;
use serde_json;
use staticfile::Static;
use url::form_urlencoded;

use errors::*;
use exit::{exit, ExitResult};
use network::{NetworkCommand, NetworkCommandResponse};

struct RequestSharedState {
    gateway: Ipv4Addr,
    server_rx: Receiver<NetworkCommandResponse>,
    network_tx: Sender<NetworkCommand>,
    exit_tx: Sender<ExitResult>,
}

impl typemap::Key for RequestSharedState {
    type Value = RequestSharedState;
}

#[derive(Debug)]
struct StringError(String);

impl fmt::Display for StringError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl StdError for StringError {
    fn description(&self) -> &str {
        &self.0
    }
}

macro_rules! get_request_ref {
    ($req:ident, $ty:ty, $err:expr) => {
        match $req.get_ref::<$ty>() {
            Ok(val) => val,
            Err(err) => {
                error!($err);
                return Err(IronError::new(err, status::InternalServerError));
            }
        }
    };
}

macro_rules! get_request_state {
    ($req:ident) => {
        get_request_ref!(
            $req,
            Write<RequestSharedState>,
            "Getting reference to request shared state failed"
        )
        .as_ref()
        .lock()
        .unwrap()
    };
}

fn exit_with_error<E>(state: &RequestSharedState, e: E, e_kind: ErrorKind) -> IronResult<Response>
where
    E: ::std::error::Error + Send + 'static,
{
    let description = e_kind.description().into();
    let err = Err::<Response, E>(e).chain_err(|| e_kind);
    exit(&state.exit_tx, err.unwrap_err());
    Err(IronError::new(
        StringError(description),
        status::InternalServerError,
    ))
}

struct RedirectMiddleware;

impl AfterMiddleware for RedirectMiddleware {
    fn catch(&self, req: &mut Request, err: IronError) -> IronResult<Response> {
        let gateway = {
            let request_state = get_request_state!(req);
            format!("{}", request_state.gateway)
        };

        if let Some(host) = req.headers.get::<headers::Host>() {
            if host.hostname != gateway {
                let url = Url::parse(&format!("http://{}/", gateway)).unwrap();
                return Ok(Response::with((status::Found, Redirect(url))));
            }
        }

        Err(err)
    }
}

pub fn start_server(
    gateway: Ipv4Addr,
    listening_port: u16,
    server_rx: Receiver<NetworkCommandResponse>,
    network_tx: Sender<NetworkCommand>,
    exit_tx: Sender<ExitResult>,
    ui_directory: &PathBuf,
) {
    let exit_tx_clone = exit_tx.clone();
    let gateway_clone = gateway;
    let request_state = RequestSharedState {
        gateway,
        server_rx,
        network_tx,
        exit_tx,
    };

    let mut router = Router::new();
    router.get("/", Static::new(ui_directory), "index");
    router.get("/networks", networks, "networks");
    router.post("/connect", connect, "connect");

    let mut assets = Mount::new();
    assets.mount("/", router);
    assets.mount("/static", Static::new(ui_directory.join("static")));
    assets.mount("/css", Static::new(ui_directory.join("css")));
    assets.mount("/img", Static::new(ui_directory.join("img")));
    assets.mount("/js", Static::new(ui_directory.join("js")));

    let cors_middleware = CorsMiddleware::with_allow_any();

    let mut chain = Chain::new(assets);
    chain.link(Write::<RequestSharedState>::both(request_state));
    chain.link_after(RedirectMiddleware);
    chain.link_around(cors_middleware);

    let address = format!("{}:{}", gateway_clone, listening_port);

    info!("Starting HTTP server on {}", &address);

    if let Err(e) = Iron::new(chain).http(&address) {
        exit(
            &exit_tx_clone,
            ErrorKind::StartHTTPServer(address, e.to_string()).into(),
        );
    }
}

fn networks(req: &mut Request) -> IronResult<Response> {
    info!("User connected to the captive portal");

    let request_state = get_request_state!(req);

    if let Err(e) = request_state.network_tx.send(NetworkCommand::Activate) {
        return exit_with_error(&request_state, e, ErrorKind::SendNetworkCommandActivate);
    }

    let networks = match request_state.server_rx.recv() {
        Ok(result) => match result {
            NetworkCommandResponse::Networks(networks) => networks,
        },
        Err(e) => return exit_with_error(&request_state, e, ErrorKind::RecvAccessPointSSIDs),
    };

    let access_points_json = match serde_json::to_string(&networks) {
        Ok(json) => json,
        Err(e) => return exit_with_error(&request_state, e, ErrorKind::SerializeAccessPointSSIDs),
    };

    Ok(Response::with((status::Ok, access_points_json)))
}

fn connect(req: &mut Request) -> IronResult<Response> {
    let ConnectRequest {
        ssid,
        identity,
        passphrase,
    } = parse_connect_request(req)?;

    debug!("Incoming `connect` to access point `{}` request", ssid);

    let request_state = get_request_state!(req);

    let command = NetworkCommand::Connect {
        ssid,
        identity,
        passphrase,
    };

    if let Err(e) = request_state.network_tx.send(command) {
        exit_with_error(&request_state, e, ErrorKind::SendNetworkCommandConnect)
    } else {
        Ok(Response::with(status::Ok))
    }
}

/// Upper bound for a `/connect` request body. An SSID is at most 32 bytes and
/// identities and passphrases are short, so this leaves ample room for
/// encoding overhead while bounding what an unauthenticated client of the open
/// portal can make the daemon buffer.
const MAX_CONNECT_BODY_LENGTH: u64 = 8 * 1024;

#[derive(Deserialize)]
struct ConnectRequest {
    ssid: String,
    identity: String,
    passphrase: String,
}

/// Parse a `/connect` body into exactly three flat string fields.
///
/// Only the UI's JSON body and a classic HTML form post are accepted. The body
/// is size-capped before it is read in full, and nothing is recursively
/// materialised or written to disk (unlike the generic `params` plugin, which
/// accepted multipart uploads and arbitrarily nested keys).
fn parse_connect_request(req: &mut Request) -> IronResult<ConnectRequest> {
    let is_json = match req.headers.get::<headers::ContentType>() {
        Some(&headers::ContentType(Mime(TopLevel::Application, SubLevel::Json, _))) => true,
        Some(&headers::ContentType(Mime(
            TopLevel::Application,
            SubLevel::WwwFormUrlEncoded,
            _,
        ))) => false,
        _ => {
            return Err(connect_request_error(
                status::UnsupportedMediaType,
                "unsupported content type",
            ))
        }
    };

    if let Some(&headers::ContentLength(length)) = req.headers.get::<headers::ContentLength>() {
        if length > MAX_CONNECT_BODY_LENGTH {
            return Err(connect_request_error(
                status::PayloadTooLarge,
                "request body too large",
            ));
        }
    }

    let mut body = Vec::new();

    if req
        .body
        .by_ref()
        .take(MAX_CONNECT_BODY_LENGTH + 1)
        .read_to_end(&mut body)
        .is_err()
    {
        return Err(connect_request_error(
            status::BadRequest,
            "reading request body failed",
        ));
    }

    if body.len() as u64 > MAX_CONNECT_BODY_LENGTH {
        return Err(connect_request_error(
            status::PayloadTooLarge,
            "request body too large",
        ));
    }

    let request = if is_json {
        parse_connect_json(&body)
    } else {
        parse_connect_form(&body)
    };

    // Never log the body itself: it carries the passphrase.
    request.ok_or_else(|| {
        connect_request_error(
            status::BadRequest,
            "expected string fields 'ssid', 'identity' and 'passphrase'",
        )
    })
}

fn parse_connect_json(body: &[u8]) -> Option<ConnectRequest> {
    // The derived Deserialize also accepts a struct written as an array, e.g.
    // ["ssid", "identity", "passphrase"]: only accept an object.
    if body.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }

    serde_json::from_slice(body).ok()
}

fn parse_connect_form(body: &[u8]) -> Option<ConnectRequest> {
    let mut ssid = None;
    let mut identity = None;
    let mut passphrase = None;

    for (key, value) in form_urlencoded::parse(body) {
        let field = match &*key {
            "ssid" => &mut ssid,
            "identity" => &mut identity,
            "passphrase" => &mut passphrase,
            _ => continue,
        };

        if field.is_some() {
            return None;
        }

        *field = Some(value.into_owned());
    }

    Some(ConnectRequest {
        ssid: ssid?,
        identity: identity?,
        passphrase: passphrase?,
    })
}

fn connect_request_error(status: status::Status, message: &str) -> IronError {
    let err = format!("Invalid `connect` request: {}", message);
    warn!("{}", err);
    IronError::new(StringError(err), status)
}
