//! Acesso assistido: as regras desta versão modificada do RustDesk (dezembro de 2026) ficam todas aqui.
//!
//! O programa do cliente só abre por outro programa, vive um atendimento e fecha:
//!   número e senha novos -> senha certa -> a pessoa clica em "Aceitar" -> atendimento -> fim
//!
//! Ele conversa com quem o abriu pela saída padrão, uma linha JSON por evento, e fecha junto com ele:
//!   {"evento":"pronto","numero":"1234567890","senha":"abcd2345"}   {"evento":"aceito"}   {"evento":"fim","motivo":"encerrado"}

use base::config::keys::*;
use hbb_common::{
    config::{self, Config},
    log, password_security,
    rand::Rng,
};
use serde_json::json;
use std::{
    collections::HashMap,
    io::{Read, Write},
    sync::{Mutex, RwLock},
    time::{Duration, Instant},
};

/// Programa do cliente (só recebe) ou, com `--features atendente`, o de quem atende (só entra).
pub const CLIENTE: bool = !cfg!(feature = "atendente");
pub const ARG_ATENDIMENTO: &str = "--atendimento";

// O endereço e a chave pública entram na montagem; sem eles o programa nem compila, para nunca sair apontando para outro servidor.
const SERVIDOR: &str = env!("SUPORTE_SERVIDOR", "defina SUPORTE_SERVIDOR com o endereço do rustdesk-server");
const CHAVE: &str = env!("SUPORTE_CHAVE", "defina SUPORTE_CHAVE com a chave pública do rustdesk-server (id_ed25519.pub)");

const _: () = {
    assert!(!SERVIDOR.is_empty() && !CHAVE.is_empty());
    // As portas são as padrão: o mesmo endereço serve para a fila de números e para a retransmissão.
    let letras = SERVIDOR.as_bytes();
    let mut i = 0;
    while i < letras.len() {
        assert!(letras[i] != b':', "SUPORTE_SERVIDOR vai sem porta");
        i += 1;
    }
};

/// Nada de servidores STUN públicos para descobrir o endereço de alguém.
pub const SEM_TERCEIROS: bool = true;

const PRAZO_CONEXAO: Duration = Duration::from_secs(60);
const PRAZO_SENHA: Duration = Duration::from_secs(2 * 60);
const PRAZO_ACEITE: Duration = Duration::from_secs(2 * 60);
const TETO: Duration = Duration::from_secs(60 * 60);
const MAX_ERROS: u32 = 5;

/// Trava as opções. Valem mais do que qualquer arquivo de configuração, menu ou nome do executável.
pub fn travar() {
    *config::APP_NAME.write().unwrap() = nome();

    por(&config::HARD_SETTINGS, &[
        ("conn-type", if CLIENTE { "incoming" } else { "outgoing" }),
        ("disable-installation", "Y"), // sem serviço e sem abrir com o Windows
        ("disable-tcp-listen", "Y"),
        ("disable-ab", "Y"),
        ("disable-account", "Y"),
        ("disable-settings", if CLIENTE { "Y" } else { "N" }),
    ]);
    por(&config::OVERWRITE_SETTINGS, &[
        (OPTION_CUSTOM_RENDEZVOUS_SERVER, SERVIDOR),
        (OPTION_RELAY_SERVER, SERVIDOR),
        (OPTION_KEY, CHAVE),
        (OPTION_API_SERVER, ""),
        ("stop-service", "N"),
        (OPTION_APPROVE_MODE, "password"), // a senha abre a pergunta; o aceite é cobrado em `connection.rs`
        (OPTION_VERIFICATION_METHOD, "use-temporary-password"), // senha fixa não existe
        (OPTION_TEMPORARY_PASSWORD_LENGTH, "8"),
        (OPTION_ACCESS_MODE, "custom"),
        (OPTION_ENABLE_KEYBOARD, "Y"),
        (OPTION_ENABLE_CLIPBOARD, "Y"), // só de quem atende para o cliente: ver `one-way-clipboard-redirection`
        (OPTION_ENABLE_FILE_TRANSFER, "Y"), // só colar arquivos, e só de quem atende para o cliente: ver `one-way-file-transfer`
        (OPTION_ENABLE_CAMERA, "N"),
        (OPTION_ENABLE_TERMINAL, "N"),
        (OPTION_ENABLE_AUDIO, "N"),
        (OPTION_ENABLE_TUNNEL, "N"),
        (OPTION_ENABLE_REMOTE_RESTART, "N"),
        (OPTION_ENABLE_REMOTE_PRINTER, "N"),
        (OPTION_ENABLE_RECORD_SESSION, "N"),
        (OPTION_ENABLE_BLOCK_INPUT, "N"),   // o cliente sempre consegue mexer e encerrar
        (OPTION_ENABLE_PRIVACY_MODE, "N"),  // a tela do cliente nunca é apagada
        (OPTION_ENABLE_LAN_DISCOVERY, "N"),
        (OPTION_ENABLE_TRUSTED_DEVICES, "N"),
        (OPTION_ALLOW_REMOTE_CONFIG_MODIFICATION, "N"),
        (OPTION_ALLOW_AUTO_RECORD_INCOMING, "N"),
        (OPTION_DIRECT_SERVER, "N"),
        (OPTION_ALLOW_WEBSOCKET, "N"),
    ]);
    por(&config::BUILTIN_SETTINGS, &[
        (OPTION_ONE_WAY_CLIPBOARD_REDIRECTION, "Y"), // o que o cliente copia não sai do computador dele
        (OPTION_ONE_WAY_FILE_TRANSFER, "Y"), // nem os arquivos; a ligação que abre as pastas é recusada em `connection.rs`
        (OPTION_ALLOW_LOGON_SCREEN_PASSWORD, "N"),
        (OPTION_ALLOW_DEEP_LINK_SERVER_SETTINGS, "N"),
        (OPTION_DISABLE_CHANGE_PERMANENT_PASSWORD, "Y"),
        (OPTION_DISABLE_CHANGE_ID, "Y"),
        (OPTION_DISABLE_UNLOCK_PIN, "Y"),
        (OPTION_REGISTER_DEVICE, "N"), // nenhum cadastro do computador em servidor
        (OPTION_HIDE_TRAY, "Y"),
        (OPTION_HIDE_HELP_CARDS, "Y"),
        (OPTION_HIDE_SECURITY_SETTINGS, "Y"),
        (OPTION_HIDE_NETWORK_SETTINGS, "Y"),
        (OPTION_HIDE_REMOTE_PRINTER_SETTINGS, "Y"),
        (OPTION_HIDE_POWERED_BY_ME, "Y"), // a autoria está na tela "Sobre"
    ]);
    por(&config::OVERWRITE_LOCAL_SETTINGS, &[
        (OPTION_LANGUAGE, "pt-br"),
        (OPTION_THEME, "dark"),
        (OPTION_ENABLE_CHECK_UPDATE, "N"), // as atualizações vêm com o programa que traz este
        (OPTION_ALLOW_AUTO_UPDATE, "N"),
        (OPTION_ENABLE_WEBRTC, "N"), // sem servidores de terceiros
        (OPTION_ENABLE_IPV6_PUNCH, "N"),
    ]);
    por(&config::DEFAULT_DISPLAY_SETTINGS, &[
        (OPTION_VIEW_STYLE, "adaptive"), // a tela inteira do cliente cabe na janela e não anda com o mouse
    ]);
    Config::set_socks(None); // nem um intermediário vindo de arquivo
}

/// O nome que aparece nas janelas. Quem distribui pode trocar em `data/nome.txt`; mais nada é lido de fora.
fn nome() -> String {
    let padrao = if CLIENTE { "Suporte Remoto" } else { "Suporte Remoto Atendente" };
    std::env::current_exe()
        .ok()
        .and_then(|exe| std::fs::read_to_string(exe.parent()?.join("data").join("nome.txt")).ok())
        .and_then(|texto| nome_valido(&texto))
        .unwrap_or_else(|| padrao.to_owned())
}

/// O nome também vira nome de pasta: só letras, números e espaços, e nunca o do original, para não mexer na
/// configuração de um RustDesk instalado. Cliente e atendente no mesmo computador precisam de nomes diferentes.
fn nome_valido(texto: &str) -> Option<String> {
    let nome = texto.trim();
    let certo = (1..=40).contains(&nome.chars().count()) && nome.chars().all(|c| c.is_alphanumeric() || c == ' ');
    (certo && !nome.eq_ignore_ascii_case("rustdesk")).then(|| nome.to_owned())
}

fn por(mapa: &RwLock<HashMap<String, String>>, opcoes: &[(&str, &str)]) {
    mapa.write().unwrap().extend(opcoes.iter().map(|(k, v)| (k.to_string(), v.to_string())));
}

/// Só estes jeitos de abrir existem. Instalar, virar serviço, pedir poder de administrador e trocar senha ficam de fora.
pub fn pode_abrir(args: &[String]) -> bool {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match (CLIENTE, args.as_slice()) {
        (_, ["--version"]) => true,
        (true, [ARG_ATENDIMENTO] | ["--cm"]) => true, // o atendimento e a janela de aceite dele
        (false, [] | ["--connect", ..]) => true,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fase {
    Conectando,
    Esperando,   // número e senha valendo
    Perguntando, // senha certa, falta a pessoa aceitar
    Atendendo,
    Fim(&'static str),
}

struct Atendimento {
    fase: Fase,
    desde: Instant,
    erros: u32,
}

impl Atendimento {
    fn novo(agora: Instant) -> Self {
        Self { fase: Fase::Conectando, desde: agora, erros: 0 }
    }

    fn mudar(&mut self, de: Fase, para: Fase, agora: Instant) -> bool {
        if self.fase != de {
            return false;
        }
        self.fase = para;
        self.desde = agora;
        true
    }

    fn senha(&mut self, certa: bool, agora: Instant) -> bool {
        if certa {
            return self.mudar(Fase::Esperando, Fase::Perguntando, agora);
        }
        self.erros += 1;
        if self.erros >= MAX_ERROS {
            self.mudar(Fase::Esperando, Fase::Fim("senha-errada"), agora);
        }
        false
    }

    fn aceitar(&mut self, agora: Instant) -> bool {
        self.mudar(Fase::Perguntando, Fase::Atendendo, agora)
    }

    /// A conexão acabou, por qualquer motivo e de qualquer lado.
    fn soltar(&mut self, agora: Instant) {
        let _ = self.mudar(Fase::Perguntando, Fase::Fim("recusado"), agora)
            || self.mudar(Fase::Atendendo, Fase::Fim("encerrado"), agora);
    }

    fn fim(&mut self, agora: Instant) -> Option<&'static str> {
        let passou = agora.saturating_duration_since(self.desde);
        let motivo = match self.fase {
            Fase::Fim(motivo) => motivo,
            Fase::Conectando if passou >= PRAZO_CONEXAO => "sem-servidor",
            Fase::Esperando if passou >= PRAZO_SENHA => "prazo",
            Fase::Perguntando if passou >= PRAZO_ACEITE => "sem-resposta",
            Fase::Atendendo if passou >= TETO => "limite",
            _ => return None,
        };
        self.fase = Fase::Fim(motivo);
        Some(motivo)
    }
}

/// O que a janela do cliente mostra.
pub fn fase() -> &'static str {
    com(|a| match a.fase {
        Fase::Conectando => "conectando",
        Fase::Esperando => "esperando",
        Fase::Perguntando => "perguntando",
        Fase::Atendendo => "atendendo",
        Fase::Fim(_) => "fim",
    })
    .unwrap_or("fim")
}

/// A pessoa fechou a janela ou clicou em encerrar.
pub fn encerrar() {
    com(|a| {
        if !matches!(a.fase, Fase::Fim(_)) {
            a.fase = Fase::Fim("encerrado");
        }
    });
}

static ATENDIMENTO: Mutex<Option<Atendimento>> = Mutex::new(None);

fn com<T>(f: impl FnOnce(&mut Atendimento) -> T) -> Option<T> {
    ATENDIMENTO.lock().unwrap().as_mut().map(f)
}

/// A única vaga do atendimento. Nasce com a senha certa e, quando a conexão some, leva o programa junto.
pub struct Vaga(());

impl Vaga {
    /// A senha morre assim que acerta: não abre uma segunda conexão, nem depois de uma queda.
    pub fn pedir(confere: impl FnOnce(&str) -> bool) -> Option<Vaga> {
        com(|a| {
            if a.fase != Fase::Esperando {
                return None;
            }
            let certa = confere(&password_security::temporary_password());
            if !a.senha(certa, Instant::now()) {
                return None;
            }
            password_security::update_temporary_password();
            Some(Vaga(()))
        })
        .flatten()
    }

    /// Chamado só pelo clique da pessoa na janela de aceite.
    pub fn aceitar(&self) -> bool {
        let aceitou = com(|a| a.aceitar(Instant::now())).unwrap_or(false);
        if aceitou {
            falar(json!({ "evento": "aceito" }));
        }
        aceitou
    }
}

impl Drop for Vaga {
    fn drop(&mut self) {
        com(|a| a.soltar(Instant::now()));
    }
}

/// Número e senha novos a cada abertura; depois vigia os prazos.
pub fn comecar() {
    if !CLIENTE {
        return;
    }
    Config::set_key_confirmed(false);
    Config::set_id(&hbb_common::rand::thread_rng().gen_range(1_000_000_000u32..2_000_000_000).to_string());
    password_security::update_temporary_password();
    *ATENDIMENTO.lock().unwrap() = Some(Atendimento::novo(Instant::now()));
    std::thread::spawn(vigiar);
    std::thread::spawn(ouvir_quem_abriu);
}

fn vigiar() {
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let agora = Instant::now();
        let no_ar = config::get_online_state() > 0 && Config::get_key_confirmed();
        if no_ar && com(|a| a.mudar(Fase::Conectando, Fase::Esperando, agora)) == Some(true) {
            falar(json!({ "evento": "pronto", "numero": Config::get_id(), "senha": password_security::temporary_password() }));
        }
        if let Some(motivo) = com(|a| a.fim(agora)).flatten() {
            log::info!("fim do atendimento: {motivo}");
            falar(json!({ "evento": "fim", "motivo": motivo }));
            std::thread::sleep(Duration::from_millis(700)); // tempo de o outro lado receber o aviso
            std::process::exit(0);
        }
    }
}

/// Quem abriu segura a entrada padrão aberta. Se fechar ou cair, ela acaba e o acesso também.
fn ouvir_quem_abriu() {
    let mut lixo = [0u8; 64];
    while matches!(std::io::stdin().read(&mut lixo), Ok(n) if n > 0) {}
    com(|a| a.fase = Fase::Fim("programa-fechou"));
}

/// Em outra linha de execução: se ninguém estiver lendo, a escrita pode travar, e o fim não pode esperar por ela.
fn falar(evento: serde_json::Value) {
    std::thread::spawn(move || dizer(evento));
}

fn dizer(evento: serde_json::Value) {
    let mut saida = std::io::stdout();
    if writeln!(saida, "{evento}").and_then(|_| saida.flush()).is_err() {
        log::warn!("quem abriu o programa não está ouvindo");
    }
}

/// Aberto com poder de administrador: avisa e não atende, porque o acesso herdaria esse poder.
pub fn recusar_administrador() {
    dizer(json!({ "evento": "fim", "motivo": "administrador" }));
}

#[cfg(test)]
mod testes {
    use super::*;

    fn esperando() -> (Atendimento, Instant) {
        let agora = Instant::now();
        let mut a = Atendimento::novo(agora);
        assert!(a.mudar(Fase::Conectando, Fase::Esperando, agora));
        (a, agora)
    }

    #[test]
    fn senha_certa_sozinha_nao_atende() {
        let (mut a, t) = esperando();
        assert!(!a.aceitar(t), "sem senha não há o que aceitar");
        assert!(a.senha(true, t));
        assert_eq!(a.fase, Fase::Perguntando);
        assert!(!a.senha(true, t), "a mesma senha não entra duas vezes");
        assert!(a.aceitar(t));
        assert!(!a.aceitar(t));
    }

    #[test]
    fn cinco_erros_encerram() {
        let (mut a, t) = esperando();
        for _ in 0..4 {
            assert!(!a.senha(false, t));
            assert_eq!(a.fim(t), None);
        }
        assert!(!a.senha(false, t));
        assert_eq!(a.fim(t), Some("senha-errada"));
        assert!(!a.senha(true, t));
    }

    #[test]
    fn prazos() {
        let (mut a, t) = esperando();
        assert_eq!(a.fim(t + PRAZO_SENHA - Duration::from_secs(1)), None);
        assert_eq!(a.fim(t + PRAZO_SENHA), Some("prazo"));
        let (mut a, t) = esperando();
        a.senha(true, t);
        assert_eq!(a.fim(t + PRAZO_ACEITE), Some("sem-resposta"));
        assert!(!a.aceitar(t), "aceitar depois do prazo não vale");
        let (mut a, t) = esperando();
        a.senha(true, t);
        a.aceitar(t);
        assert_eq!(a.fim(t + PRAZO_ACEITE), None);
        assert_eq!(a.fim(t + TETO), Some("limite"));
    }

    #[test]
    fn conexao_que_some_encerra() {
        let (mut a, t) = esperando();
        a.soltar(t);
        assert_eq!(a.fim(t), None, "quem errou a senha não derruba quem está esperando");
        a.senha(true, t);
        a.soltar(t);
        assert_eq!(a.fim(t), Some("recusado"));
        let (mut a, t) = esperando();
        a.senha(true, t);
        a.aceitar(t);
        a.soltar(t);
        assert_eq!(a.fim(t), Some("encerrado"));
    }

    #[test]
    fn jeitos_de_abrir() {
        let abre = |linha: &str| pode_abrir(&linha.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
        for arg in [
            "--service", "--server", "--install-service", "--silent-install", "--tray", "--password", "--config",
            "--option", "--portable-service", "--elevate", "--run-as-system", "--quick_support", "--no-server",
        ] {
            assert!(!abre(arg), "{arg}");
            assert!(!abre(&format!("{arg} --cm")), "{arg} --cm");
            assert!(!abre(&format!("--atendimento {arg}")), "--atendimento {arg}");
        }
        assert_eq!(abre("--atendimento"), CLIENTE);
        assert_eq!(abre("--cm"), CLIENTE);
        assert_eq!(abre(""), !CLIENTE, "o do cliente só abre por outro programa");
        assert_eq!(abre("--connect 123"), !CLIENTE, "o do cliente não entra em ninguém");
        assert!(!abre("--cm --connect 123"));
    }

    #[test]
    fn nomes() {
        assert_eq!(nome_valido(" Suporte Ágil 2 \r\n").as_deref(), Some("Suporte Ágil 2"));
        for ruim in ["", "  ", "../fora", "a\\b", "a\nb", "C:", "RustDesk", &"a".repeat(41)] {
            assert_eq!(nome_valido(ruim), None, "{ruim:?}");
        }
    }

    #[test]
    fn opcoes_travadas() {
        travar();
        Config::set_option("approve-mode".into(), "click".into());
        Config::set_option("enable-terminal".into(), "Y".into());
        Config::set_option("custom-rendezvous-server".into(), "outro.exemplo.com".into());
        assert_eq!(Config::get_option("approve-mode"), "password");
        assert_eq!(Config::get_option("enable-terminal"), "N");
        assert_eq!(Config::get_option("custom-rendezvous-server"), SERVIDOR);
        assert_eq!(crate::get_builtin_option(OPTION_ONE_WAY_CLIPBOARD_REDIRECTION), "Y");
        assert_eq!(crate::get_builtin_option(OPTION_ONE_WAY_FILE_TRANSFER), "Y");
        assert!(!password_security::permanent_enabled());
        assert!(!password_security::hide_cm(), "a janela de aceite nunca fica escondida");
        assert_eq!(config::UserDefaultConfig::load().get(OPTION_VIEW_STYLE), "adaptive");
    }
}
