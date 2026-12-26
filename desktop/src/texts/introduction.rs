//! The pt-BR texts of the introduction.

use botbullpen::agent_installation::{InstallFailure, SetupProgram};

use crate::office_state::{InstallRefusal, IntroductionStep, WhyNotInstalled};

pub const PREPARE_PROGRAMS: &str = "Preparar os programas";
pub const LATER: &str = "Deixar para depois";
pub const TO_THE_OFFICE: &str = "Ir para o escritório";
pub const CONTINUE: &str = "Continuar";
pub const OFFICIAL_PAGE: &str = "Página oficial";
/// Before the name of a page, for who only hears the screen.
pub const OPENS_IN_THE_BROWSER: &str = "abre no navegador";
pub const PAGE_DID_NOT_OPEN: &str = "O navegador não abriu. Copie o endereço e abra você mesmo:";

pub const WELCOME_TITLE: &str = "Boas-vindas ao BotBullpen";
pub const WELCOME: &str = "Aqui você faz um pedido, uma equipe de agentes de IA planeja, implementa e revisa, e você acompanha \
     tudo neste escritório.";
pub const WELCOME_NEXT: &str = "Antes do primeiro pedido, vamos preparar os programas dos agentes. Nada é instalado sem o seu clique.";
/// For who does not see the picture.
pub const PICTURE_OF_THE_OFFICE: &str =
    "Desenho do escritório, com a equipe esperando o primeiro pedido.";
pub const PICTURE_OF_THE_ORCHESTRATOR: &str =
    "Desenho de quem coordena a equipe, na mesa do escritório.";
pub const BEGIN: &str = "Vamos preparar";

pub const INSTALL_ALL: &str = "Instalar tudo";
pub const INSTALL_MARKED: &str = "Instalar os marcados";
pub const WITHOUT_INSTALLING: &str = "Continuar sem instalar";
pub const INSTALL_BY_HAND: &str = "Neste sistema o BotBullpen não instala sozinho, porque isso ainda não foi testado. Use a página oficial de \
     cada programa e depois confira de novo.";
pub const MISSING: &str = "Falta instalar";
pub const TOO_OLD: &str = "Versão antiga";
pub const WRONG_PATH: &str = "Caminho errado";
pub const NEW_IN_BOTBULLPEN: &str = "Novo no BotBullpen.";
pub const ACCEPTS_TERMS: &str = "Instalar significa aceitar os termos:";
pub const NEEDS_NO_ADMINISTRATOR: &str = "Não precisa de administrador.";
pub const MAY_ASK_FOR_ADMINISTRATOR: &str = "O Windows pode pedir um administrador.";
pub const COULD_NOT_LOOK: &str = "Não deu para olhar. Confira de novo.";

pub const WAITS_ITS_TURN: &str = "Na fila";
pub const INSTALLING: &str = "Instalando...";
pub const NOT_INSTALLED: &str = "Não instalou";
pub const INSTALLED: &str = "Instalado";
pub const CANCELLED: &str = "Cancelado";
pub const CANCELLING: &str = "Cancelando...";
pub const DETAILS: &str = "Detalhes";
pub const DETAILS_EXPLAINED: &str =
    "O fim do que o instalador escreveu. São palavras dele, não do BotBullpen.";
pub const MEANWHILE: &str = "Pode levar alguns minutos. Você pode ir para o escritório: só não dá para começar uma execução antes de terminar.";

pub const SIGN_IN: &str = "Entrar";
pub const SKIP: &str = "Pular";
pub const SKIPPED: &str = "Fica para depois";
pub const WITHOUT_SIGNING_IN: &str = "Continuar sem entrar";
pub const NO_PASSWORDS: &str = "“Entrar” abre o login oficial do próprio programa, em uma janela dele e no navegador. O BotBullpen nunca pede, \
     vê nem guarda senha, código ou token.";
pub const WITHOUT_SESSION: &str = "Sem sessão";
pub const UNKNOWN_SESSION: &str = "Não disse se há sessão";
pub const SIGNED_IN: &str = "Com sessão";
pub const IN_THE_WINDOW: &str = "Esperando você";
pub const WINDOW_IS_OPEN: &str =
    "A janela do login está aberta. Termine por lá: quando ela fechar, eu confiro.";
pub const CLOSED_WITHOUT_SESSION: &str =
    "A janela fechou e ainda não há sessão. Tente de novo, ou pule.";
pub const WINDOW_DID_NOT_OPEN: &str =
    "Não deu para abrir a janela do login. Abra um terminal e rode:";

pub const REOPEN_AFTER_GIT: &str = "O Git acabou de ser instalado. Feche e abra o BotBullpen antes do primeiro pedido, para os agentes também \
     acharem o Git.";
pub const LATER_IN_THE_SETTINGS: &str = "O que ficou faltando pode ser feito depois, em Configurações, no botão “Preparar os programas”.";

pub const SEE_THE_INSTALLATION: &str = "Ver a instalação";
pub const CLOSE_TITLE: &str = "Fechar durante a instalação?";
pub const CLOSE_EXPLAINED: &str = "A instalação é cancelada antes de o programa fechar, com tudo o que ela abriu. O que já foi instalado fica.";
pub const CANCEL_AND_CLOSE: &str = "Cancelar e fechar";
pub const KEEP_INSTALLING: &str = "Continuar instalando";
pub const CLOSING_EXPLAINED: &str =
    "Esperando a instalação parar. Depois disso, o programa fecha sozinho.";
pub const FORCE_CLOSE_EXPLAINED: &str =
    "Está demorando. Se você fechar agora, o Windows encerra o que a instalação ainda tem aberto.";

#[must_use]
pub fn program_name(program: SetupProgram) -> &'static str {
    match program {
        SetupProgram::Claude => "Claude Code",
        SetupProgram::Antigravity => "Antigravity",
        SetupProgram::Codex => "Codex",
        SetupProgram::Git => "Git",
    }
}

/// What it is for, in the words of who never heard of it.
#[must_use]
pub fn purpose(program: SetupProgram) -> &'static str {
    match program {
        SetupProgram::Claude => "O agente que planeja e implementa.",
        SetupProgram::Antigravity => "O agente que revisa, com o Gemini.",
        SetupProgram::Codex => "Mais um agente para a equipe.",
        SetupProgram::Git => "Mostra o que os agentes mudaram nos arquivos.",
    }
}

#[must_use]
pub fn origin(maker: &str, source: &str) -> String {
    format!("Feito por {maker}. Vem de {source}.")
}

/// The short name of each step, for the row that tells how far the user is.
#[must_use]
pub fn step_name(step: IntroductionStep) -> &'static str {
    match step {
        IntroductionStep::Welcome => "Boas-vindas",
        IntroductionStep::Programs => "Programas",
        IntroductionStep::Installation => "Instalação",
        IntroductionStep::SignIn => "Contas",
        IntroductionStep::End => "Pronto",
    }
}

#[must_use]
pub fn install_refusal(refusal: InstallRefusal) -> &'static str {
    match refusal {
        InstallRefusal::AgentsAreWorking => {
            "Os agentes estão trabalhando. Espere a execução terminar para instalar."
        }
        InstallRefusal::Closing => "O programa está fechando.",
        InstallRefusal::AlreadyInstalling => "Já há uma instalação.",
        InstallRefusal::NothingToInstall => "Marque o que você quer instalar.",
    }
}

pub const WAIT_TO_SIGN_IN: &str =
    "Os agentes estão trabalhando. Espere a execução terminar para entrar.";
pub const UPDATE_CLAUDE: &str = "claude update";

#[must_use]
pub fn oldest_accepted(version: &str) -> String {
    format!("O BotBullpen precisa da versão {version} ou mais nova. Abra um terminal e rode:")
}

/// What happened, and then what the user can do about it.
#[must_use]
pub fn why_not_installed(why: WhyNotInstalled) -> String {
    let failure = match why {
        WhyNotInstalled::NotFound => {
            return "O instalador disse que terminou, mas o programa não apareceu na pasta dele. Tente de novo, ou \
                    instale pela página oficial."
                .to_owned();
        }
        WhyNotInstalled::Installer(failure) => failure,
    };
    let text = match failure {
        InstallFailure::NoInternet => {
            "Não deu para chegar ao endereço oficial. Confira a internet e tente de novo."
        }
        InstallFailure::UnexpectedAnswer => {
            "O endereço oficial não respondeu com o instalador, e nada foi executado. Se a sua rede pede login no \
             navegador, entre nela e tente de novo."
        }
        InstallFailure::Blocked => {
            "O antivírus ou uma regra deste computador bloqueou o instalador. O BotBullpen não desliga proteções: fale \
             com quem cuida do computador, ou use a página oficial."
        }
        InstallFailure::NoWinGet => {
            "Falta o WinGet, o instalador de programas do Windows. Baixe o Git pela página oficial e depois confira \
             de novo."
        }
        InstallFailure::NeedsAdministrator => {
            "O Windows pediu um administrador, e a permissão não veio. Tente de novo e aceite, ou use a página oficial."
        }
        InstallFailure::AnotherInstallation => {
            "O Windows já está instalando outra coisa. Espere ela terminar e tente de novo."
        }
        InstallFailure::NeedsRestart => {
            "O Windows precisa ser reiniciado para terminar. Reinicie e depois confira de novo."
        }
        InstallFailure::DiskIsFull => "O disco está cheio. Libere espaço e tente de novo.",
        InstallFailure::PlacesAreWrong => {
            "O caminho deste programa nas configurações, ou a pasta do projeto, não serve. Corrija e tente de novo."
        }
        InstallFailure::EndedWithError(Some(code)) => {
            return format!(
                "O instalador parou com um erro (código {code}). Veja os detalhes, tente de novo ou use a página \
                 oficial."
            );
        }
        InstallFailure::EndedWithError(None) => {
            "O instalador foi encerrado no meio. Tente de novo, ou use a página oficial."
        }
        InstallFailure::CouldNotStart(_) => {
            "Não deu para abrir o instalador. Tente de novo, ou use a página oficial."
        }
        InstallFailure::NotOnThisSystem => INSTALL_BY_HAND,
        InstallFailure::Cancelled => "Você cancelou. Dá para tentar de novo quando quiser.",
    };
    text.to_owned()
}

/// What the character says in each moment.
pub mod speech {
    pub const CHECKING: &str = "Estou olhando o que já está no computador.";
    pub const SOMETHING_IS_MISSING: &str = "Falta pouco! Eu instalo, você só escolhe.";
    pub const NOTHING_IS_MISSING: &str = "Já está tudo no computador. Que beleza!";
    pub const NEEDS_YOUR_HAND: &str = "Quase tudo certo. Um deles precisa de você.";
    pub const INSTALLING: &str = "Deixa comigo. Instalo um de cada vez.";
    pub const CANCELLING: &str = "Parando tudo com cuidado...";
    pub const CANCELLED: &str = "Tudo bem, paramos por aqui.";
    pub const INSTALLED: &str = "Prontinho, tudo instalado!";
    pub const HAS_FAILED: &str = "Ih, algo não deu certo. Olha aí ao lado.";
    pub const SIGN_IN: &str = "Agora é com você: só falta entrar nas suas contas.";
    pub const WAITING_FOR_YOU: &str = "Pode entrar com calma. Eu espero aqui.";
    pub const ALL_READY: &str = "Equipe completa! Bora trabalhar?";
    pub const PART_READY: &str = "Dá para começar. O resto fica para depois.";
    pub const NOTHING_READY: &str = "Sem problema. Quando quiser, a gente prepara.";
}
