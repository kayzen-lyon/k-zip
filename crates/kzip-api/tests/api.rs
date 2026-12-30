use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use kzip_api::{Config, router};
use kzip_core::create::{MemoryOutput, Meta, WriteOptions, writer};
use serde_json::Value;
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn zip(name: &str) -> Vec<u8> {
    let out = MemoryOutput::default();
    let mut w = writer(Box::new(out.clone()), &WriteOptions::default()).unwrap();
    let meta = Meta { path: name.into(), size: Some(2), ..Meta::default() };
    w.file(&meta, &mut &b"ok"[..]).unwrap();
    w.finish().unwrap();
    out.into_bytes()
}

fn app(root: Option<&std::path::Path>) -> Router {
    let config = Config {
        root: root.map(Into::into),
        max_upload_bytes: 10_000,
        scanners: Vec::new(),
        ..Config::new(TOKEN.into())
    };
    router(config).unwrap()
}

fn request(method: &str, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "127.0.0.1:7319")
        .header("authorization", format!("Bearer {TOKEN}"))
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn acces_refuse() {
    let app = app(None);
    let url = "/api/v1/archive/formats";
    let ok = send(&app, request("GET", url).body(Body::empty()).unwrap()).await;
    assert_eq!(ok.0, StatusCode::OK);
    let bare = Request::get(url).header("host", "localhost");
    assert_eq!(send(&app, bare.body(Body::empty()).unwrap()).await.0, StatusCode::UNAUTHORIZED);
    let wrong = Request::get(url).header("host", "localhost").header("authorization", "Bearer non");
    assert_eq!(send(&app, wrong.body(Body::empty()).unwrap()).await.0, StatusCode::UNAUTHORIZED);
    let rebinding = Request::get(url).header("host", "pirate.example").header("authorization", format!("Bearer {TOKEN}"));
    assert_eq!(send(&app, rebinding.body(Body::empty()).unwrap()).await.0, StatusCode::FORBIDDEN);
    let web = request("GET", url).header("origin", "https://pirate.example");
    assert_eq!(send(&app, web.body(Body::empty()).unwrap()).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn inspection() {
    let app = app(None);
    let call = request("POST", "/api/v1/archive/inspect?name=a.zip").body(Body::from(zip("../fuite.txt"))).unwrap();
    let (status, body) = send(&app, call).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["findings"][0]["code"], "path_traversal");
    let big = request("POST", "/api/v1/archive/inspect").body(Body::from(vec![0; 20_000])).unwrap();
    assert_eq!(send(&app, big).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    let junk = request("POST", "/api/v1/archive/inspect").body(Body::from("pas une archive")).unwrap();
    assert_eq!(send(&app, junk).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn analyse_en_tache_de_fond() {
    let app = app(None);
    let call = request("POST", "/api/v1/security/scan?name=a.zip").body(Body::from(zip("facture.pdf.exe"))).unwrap();
    let (status, body) = send(&app, call).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let url = format!("/api/v1/security/jobs/{}", body["id"].as_str().unwrap());
    for _ in 0..100 {
        let (_, body) = send(&app, request("GET", &url).body(Body::empty()).unwrap()).await;
        if body["state"] == "done" {
            assert_eq!(body["report"]["verdict"], "suspicious");
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("analyse jamais terminée");
}

#[tokio::test]
async fn extraction_bornee_a_la_racine() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("racine");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("a.zip"), zip("a.txt")).unwrap();
    std::fs::write(parent.path().join("dehors.zip"), zip("a.txt")).unwrap();
    let app = app(Some(&root));
    let call = |archive: &str, destination: &str| {
        let body = serde_json::json!({ "archive": archive, "destination": destination }).to_string();
        request("POST", "/api/v1/archive/extract")
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap()
    };
    let (status, body) = send(&app, call("a.zip", "sortie")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["destination"], "sortie");
    assert!(root.join("sortie/a.txt").exists());
    for (archive, destination) in [("../dehors.zip", "x"), ("a.zip", "../x"), ("a.zip", "C:/x"), ("/a.zip", "x")] {
        assert_eq!(send(&app, call(archive, destination)).await.0, StatusCode::BAD_REQUEST, "{archive} {destination}");
    }
    let closed = self::app(None);
    assert_eq!(send(&closed, call("a.zip", "x")).await.0, StatusCode::FORBIDDEN);
}

/// Fermer le service en pleine analyse ne laisse pas l'archive reçue sur le disque.
#[test]
fn fermer_efface_l_archive_recue() {
    use std::io::{Read, Write};
    use std::sync::mpsc::{Sender, channel};

    struct Slow(std::sync::Mutex<Sender<std::path::PathBuf>>);
    impl kzip_security::Scanner for Slow {
        fn info(&self) -> kzip_security::ScannerInfo {
            kzip_security::ScannerInfo { id: "lent".into(), name: "Lent".into() }
        }
        fn scan(&self, _: &str, _: &[u8]) -> kzip_security::Outcome {
            let copy = std::fs::read_dir(std::env::temp_dir())
                .unwrap()
                .flatten()
                .map(|e| e.path().join("copie-a-effacer.zip"))
                .find(|p| p.is_file());
            self.0.lock().unwrap().send(copy.unwrap()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));
            kzip_security::Outcome::NothingFound
        }
    }
    let (sender, seen) = channel();
    let config = Config { scanners: vec![Box::new(Slow(sender.into()))], ..Config::new(TOKEN.into()) };
    let service = kzip_api::start(config, 0).unwrap();
    let body = zip("a.txt");
    let mut stream = std::net::TcpStream::connect(service.address).unwrap();
    write!(
        stream,
        "POST /api/v1/security/scan?name=copie-a-effacer.zip HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        service.address,
        body.len()
    )
    .unwrap();
    stream.write_all(&body).unwrap();
    stream.read_to_end(&mut Vec::new()).unwrap();
    let copy = seen.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
    assert!(copy.is_file());
    service.close();
    assert!(!copy.exists(), "{}", copy.display());
}
