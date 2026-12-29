//! ClamAV, par son service local `clamd` (commande INSTREAM). K. Zip ne contacte que la
//! machine elle-même : ni ClamAV ni ses signatures ne sont embarqués.

use crate::scanner::{Outcome, Scanner, ScannerInfo};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;

const CONNECT: Duration = Duration::from_millis(300);
const ANSWER: Duration = Duration::from_secs(60);
const CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone)]
enum Address {
    Tcp(SocketAddr),
    #[cfg(unix)]
    Socket(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Clamd(Address);

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

impl Clamd {
    /// Cherche un service aux adresses habituelles, sur cette machine seulement.
    ///
    /// Jamais dans `/tmp` : n'importe quel utilisateur pourrait y poser un faux service.
    pub fn detect() -> Option<Self> {
        #[cfg(unix)]
        let sockets = [
            "/run/clamav/clamd.ctl",
            "/var/run/clamav/clamd.ctl",
            "/run/clamd.scan/clamd.sock",
            "/opt/homebrew/var/run/clamav/clamd.sock",
        ]
        .map(|path| Address::Socket(path.into()));
        #[cfg(not(unix))]
        let sockets: [Address; 0] = [];
        let port = Address::Tcp(SocketAddr::from(([127, 0, 0, 1], 3310)));
        sockets.into_iter().chain([port]).map(Self).find(Self::answers)
    }

    pub fn at(address: SocketAddr) -> Self {
        Self(Address::Tcp(address))
    }

    fn answers(&self) -> bool {
        self.command(b"zPING\0", &[]).is_ok_and(|reply| reply.starts_with("PONG"))
    }

    fn connect(&self) -> io::Result<Box<dyn Stream>> {
        match &self.0 {
            Address::Tcp(address) => {
                let stream = TcpStream::connect_timeout(address, CONNECT)?;
                stream.set_read_timeout(Some(ANSWER))?;
                stream.set_write_timeout(Some(ANSWER))?;
                Ok(Box::new(stream))
            }
            #[cfg(unix)]
            Address::Socket(path) => {
                let stream = std::os::unix::net::UnixStream::connect(path)?;
                stream.set_read_timeout(Some(ANSWER))?;
                stream.set_write_timeout(Some(ANSWER))?;
                Ok(Box::new(stream))
            }
        }
    }

    fn command(&self, command: &[u8], body: &[u8]) -> io::Result<String> {
        let mut stream = self.connect()?;
        stream.write_all(command)?;
        if command.starts_with(b"zINSTREAM") {
            for chunk in body.chunks(CHUNK) {
                let len = u32::try_from(chunk.len()).unwrap_or(0);
                stream.write_all(&len.to_be_bytes())?;
                stream.write_all(chunk)?;
            }
            stream.write_all(&[0; 4])?;
        }
        stream.flush()?;
        let mut reply = Vec::new();
        stream.take(4096).read_to_end(&mut reply)?;
        Ok(String::from_utf8_lossy(&reply).trim_end_matches(['\0', '\n']).to_owned())
    }
}

fn parse(reply: &str) -> Outcome {
    let reply = reply.strip_prefix("stream: ").unwrap_or(reply);
    if reply == "OK" {
        Outcome::NothingFound
    } else if let Some(name) = reply.strip_suffix(" FOUND") {
        Outcome::Threat(name.to_owned())
    } else {
        Outcome::Unavailable(format!("ClamAV a répondu : {reply}"))
    }
}

impl Scanner for Clamd {
    fn info(&self) -> ScannerInfo {
        ScannerInfo { id: "clamav".into(), name: "ClamAV".into() }
    }

    fn scan(&self, _name: &str, data: &[u8]) -> Outcome {
        match self.command(b"zINSTREAM\0", data) {
            Ok(reply) => parse(&reply),
            Err(error) => Outcome::Unavailable(format!("ClamAV ne répond pas : {error}")),
        }
    }

    /// Valeur par défaut de `StreamMaxLength`.
    fn max_bytes(&self) -> u64 {
        25 * 1024 * 1024
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn reponses() {
        assert_eq!(parse("stream: OK"), Outcome::NothingFound);
        assert_eq!(parse("stream: Eicar-Test FOUND"), Outcome::Threat("Eicar-Test".into()));
        assert!(matches!(parse("INSTREAM size limit exceeded. ERROR"), Outcome::Unavailable(_)));
        assert!(matches!(parse(""), Outcome::Unavailable(_)));
    }

    #[test]
    fn protocole() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = [0; 10];
            stream.read_exact(&mut head).unwrap();
            assert_eq!(&head, b"zINSTREAM\0");
            let mut body = Vec::new();
            loop {
                let mut len = [0; 4];
                stream.read_exact(&mut len).unwrap();
                let len = u32::from_be_bytes(len) as usize;
                if len == 0 {
                    break;
                }
                let mut chunk = vec![0; len];
                stream.read_exact(&mut chunk).unwrap();
                body.extend(chunk);
            }
            stream.write_all(b"stream: Faux.Virus FOUND\0").unwrap();
            body.len()
        });
        let outcome = Clamd::at(address).scan("x", &vec![7; 150_000]);
        assert_eq!(outcome, Outcome::Threat("Faux.Virus".into()));
        assert_eq!(server.join().unwrap(), 150_000);
    }

    #[test]
    fn service_absent() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(matches!(Clamd::at(closed).scan("x", b"y"), Outcome::Unavailable(_)));
    }
}
