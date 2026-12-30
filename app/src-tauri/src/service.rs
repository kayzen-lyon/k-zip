//! Service sans fenêtre, pour un logiciel qui lance lui-même K. Zip (`--service`).
//!
//! Le jeton arrive par l'entrée standard : il n'apparaît ni dans la ligne de commande, ni sur
//! le disque. L'adresse repart par la sortie standard. Le service s'arrête quand l'appelant
//! ferme l'entrée, même s'il s'arrête brutalement : rien ne reste ouvert derrière lui.

use std::io::{self, BufRead, Read, Write};

pub const OPTION: &str = "--service";
const MAX_TOKEN: u64 = 256;

pub fn run(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut token = String::new();
    input.by_ref().take(MAX_TOKEN).read_line(&mut token)?;
    // Port libre choisi par le système ; extraction désactivée, faute de dossier autorisé.
    let service = kzip_api::start(kzip_api::Config::new(token.trim().to_owned()), 0)?;
    writeln!(output, "http://{}/api/v1", service.address)?;
    output.flush()?;
    let waited = io::copy(&mut input, &mut io::sink());
    service.close();
    waited.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;
    use std::net::TcpStream;
    use std::sync::mpsc;
    use std::time::Duration;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn call(address: &str, token: &str) -> String {
        let mut stream = TcpStream::connect(address).expect("service joignable");
        let request = format!(
            "GET /api/v1/archive/formats HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).expect("demande envoyée");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("réponse lue");
        answer
    }

    #[test]
    fn repond_au_jeton_recu_puis_s_arrete_avec_l_appelant() {
        let (input, mut to_service) = io::pipe().expect("tube");
        let (from_service, output) = io::pipe().expect("tube");
        let (ended, end) = mpsc::channel();
        std::thread::spawn(move || ended.send(run(BufReader::new(input), output)));

        writeln!(to_service, "{TOKEN}").expect("jeton envoyé");
        let mut url = String::new();
        BufReader::new(from_service).read_line(&mut url).expect("adresse reçue");
        let address = url.trim().strip_prefix("http://").and_then(|u| u.strip_suffix("/api/v1")).expect("adresse");
        assert!(address.starts_with("127.0.0.1:"), "{address}");
        assert!(call(address, TOKEN).starts_with("HTTP/1.1 200"));
        assert!(call(address, "autre-jeton-0123456789").starts_with("HTTP/1.1 401"));

        drop(to_service);
        end.recv_timeout(Duration::from_secs(10)).expect("service arrêté").expect("arrêt sans erreur");
    }

    #[test]
    fn refuse_de_demarrer_sans_vrai_jeton() {
        for token in ["", "\n", "court\n"] {
            let mut output = Vec::new();
            assert!(run(token.as_bytes(), &mut output).is_err());
            assert!(output.is_empty());
        }
    }
}
