//! The pt-BR texts that belong only to the window. The ones about what the core tells are in
//! `botbullpen::presentation`.

pub mod introduction;
pub mod looks;

use botbullpen::agent_installation::CAN_INSTALL;
use botbullpen::agents::{AgentKind, AgentMode, QuotaWindow, ResetTime, WindowKind};
use botbullpen::orchestration::{Role, Verdict};
use botbullpen::presentation::{agent_name, role_name};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::clean_text::CleanMessage;
use crate::office_state::{
    DeskStatus, ListsState, OutcomeKind, ResultTab, StartRefusal, WhatToDo, moment,
};
use crate::permission_queue::WhenToAllow;

pub const NOT_INFORMED: &str = "não informado";
/// The same about a renewal.
const RENEWAL_NOT_INFORMED: &str = "não informada";

pub const PROJECT: &str = "Projeto";
pub const NO_PROJECT: &str = "Nenhum projeto escolhido";
pub const CLICK_TO_CHOOSE: &str = "Clique para escolher a pasta";
pub const PROJECT_IS_LOCKED: &str = "O projeto não muda durante a execução.";
pub const CHOOSE_FOLDER: &str = "Escolher pasta";
pub const CHOOSE_THE_PROJECT: &str = "Escolher a pasta do projeto";
/// Of the dialog of the system.
pub const CHOOSE_FOLDER_TITLE: &str = "Escolha a pasta do projeto";
pub const RECENT_PROJECTS: &str = "Recentes";
pub const CHECKING_THE_FOLDER: &str = "Conferindo a pasta...";
pub const GIVE_UP_CHOICE: &str = "Desistir da troca";
pub(crate) const FOLDER_DIALOG_DID_NOT_OPEN: &str =
    "Não deu para abrir a janela de escolher a pasta. Tente de novo.";
pub const CONNECTORS_ON: &str = "Conectores ligados";
pub const CONNECTORS_EXPLAINED: &str = "Os implementadores que usam o Claude ou o Codex podem usar os conectores da sua conta, que chegam a serviços \
     externos. No modo automático, o próprio agente pode aprovar o uso de um conector, sem o seu clique. No modo manual, o \
     Codex nega esses pedidos. Um plugin instalado no seu Codex pode usar o computador e o navegador.";
/// The figure depends on the connectors of each account, so none is told.
pub const CONNECTORS_COST: &str = "Eles gastam mais da sua cota, porque cada conector ocupa um pedaço de toda conversa do agente.";
pub const CONNECTORS_TITLE: &str = "Ligar os conectores?";
pub const TURN_CONNECTORS_ON: &str = "Ligar os conectores";
pub const CONNECTORS: &str = "Conectores dos implementadores";
pub const CONNECTORS_ARE_OFF: &str = "Desligados";
pub const CONNECTORS_ARE_ON: &str = "Ligados";
pub const CONNECTORS_OF_THE_TEAM: &str = "Vale para quem implementa com o Claude ou o Codex. Ligados, eles gastam mais da cota e chegam a serviços externos. No modo \
     automático, o próprio agente pode aprovar o uso de um conector, sem o seu clique. No modo manual, o Codex nega esses \
     pedidos. Um plugin instalado no seu Codex pode usar o computador e o navegador.";
pub const SETTINGS: &str = "Configurações";
pub const THEME: &str = "Tema";
pub const THEME_OF_THE_SYSTEM: &str = "Do sistema";
pub const LIGHT_THEME: &str = "Claro";
pub const DARK_THEME: &str = "Escuro";
pub const MOVEMENT: &str = "Movimento";
pub const WHOLE_MOVEMENT: &str = "Normal";
pub const LESS_MOVEMENT: &str = "Menos movimento";
pub const IN_ANOTHER_PROGRAM: &str = "Quando você estiver em outro programa";
pub const ANIMATIONS_GO_ON: &str = "Continuar as animações";
pub const ANIMATIONS_STOP: &str = "Parar as animações";
pub const ANIMATIONS_GO_ON_IN_ANOTHER_PROGRAM: &str =
    "Continuar as animações quando você estiver em outro programa";
pub const ANIMATIONS_STOP_IN_ANOTHER_PROGRAM: &str =
    "Parar as animações quando você estiver em outro programa";
pub const IN_ANOTHER_PROGRAM_EXPLAINED: &str = "Os agentes trabalham do mesmo jeito, e os pedidos deles continuam aparecendo. Se um jogo ou um filme em tela cheia \
cobrir esta janela, ou se você minimizá-la, as animações já param sozinhas.";
pub const BALLOONS: &str = "Balões";
pub const BALLOONS_ARE_SHOWN: &str = "Mostrar";
pub const BALLOONS_ARE_HIDDEN: &str = "Esconder";
pub const BALLOONS_EXPLAINED: &str = "As palavras são do que cada agente contou, e os desenhos são enfeite. O !, o x e o sono são avisos: aparecem sempre.";
pub const FULL_SCREEN: &str = "Tela cheia";
pub const FULL_SCREEN_IS_OFF: &str = "Desligada";
pub const FULL_SCREEN_IS_ON: &str = "Ligada";
pub const FULL_SCREEN_EXPLAINED: &str = "Ligada, esconde o título da janela e a barra de tarefas. Para sair, volte aqui e escolha \"Desligada\".";
pub const OFFICE_STYLE: &str = "Escritório";
pub const STARTUP_STYLE: &str = "Startup";
pub const CORPORATE_STYLE: &str = "Corporativo";
pub const GAMER_STYLE: &str = "Gamer";
pub const SEARCH_FOR_THE_PROGRAM: &str = "Procurar sozinho";
pub const PROGRAMS_EXPLAINED: &str = "Vazio procura sozinho. Para usar outro, escreva o caminho completo do arquivo do programa, fora da pasta do \
     projeto.";
pub const PROGRAMS_ARE_LOCKED: &str = "Os caminhos ficam travados durante a execução.";
pub const SEE_THE_CHECK: &str = "Ver a conferência";
pub const FAILURE_LOG: &str = "Registro de falhas";
pub const FAILURE_LOG_EXPLAINED: &str = "Guarda só quando e onde o programa falhou. Não tem pedidos, textos dos agentes nem dados das contas.";
pub const OPEN_FAILURE_LOG_FOLDER: &str = "Abrir a pasta do registro de falhas";
pub(crate) const DATA_FOLDER_DID_NOT_OPEN: &str =
    "Não deu para abrir a pasta do registro de falhas:";
pub(crate) const NO_FAILURE_LOG: &str =
    "Não achei a sua pasta de dados, e por isso não há registro de falhas.";
pub const LICENSES: &str = "Licenças";
pub const LICENSES_EXPLAINED: &str = "O programa usa bibliotecas e fontes de outras pessoas. Os avisos de licença delas vêm junto com ele.";
pub const OPEN_LICENSES_FOLDER: &str = "Abrir a pasta das licenças";
pub(crate) const LICENSES_FOLDER_DID_NOT_OPEN: &str =
    "Não deu para abrir a pasta das licenças. Ela só existe no programa instalado:";
/// In a window of the system, because the one of the program is not there: it did not open, or it closed by itself.
pub const PROGRAM_FAILED: &str = "O BotBullpen parou por causa de uma falha. Se havia agentes trabalhando, eles também pararam, e o que \
     já tinham mudado continua no projeto.";
/// In the place of [`PROGRAM_FAILED`], when neither Vulkan nor DirectX 12 has a card that serves. The menus are the ones of
/// <https://support.microsoft.com/pt-br/windows/hardware/drivers/automatically-get-recommended-and-updated-hardware-drivers>.
pub const NO_VIDEO_CARD_SERVES: &str = "O BotBullpen não abriu porque não conseguiu usar o vídeo deste computador.\n\n\
     Atualizar o driver de vídeo costuma resolver:\n\
     - Windows 11: Configurações > Windows Update > Opções avançadas > Atualizações opcionais.\n\
     - Windows 10: Configurações > Atualização e Segurança > Windows Update > Exibir atualizações opcionais.\n\
     - Se não aparecer nada ali, procure o driver no site de quem fez a placa de vídeo. O nome dela está em \
     Gerenciador de Dispositivos > Adaptadores de vídeo.\n\n\
     Se continuar, talvez este computador não tenha uma placa de vídeo que sirva. O programa precisa de Vulkan ou \
     DirectX 12.";
pub const WHERE_THE_FAILURE_IS: &str =
    "O registro da falha está neste arquivo, sem nenhum texto seu:";
pub const FAILURE_LOG_DID_NOT_START: &str =
    "Não deu para começar o registro de falhas. O programa vai abrir assim mesmo. O motivo:";
pub const SETTINGS_ARE_NOT_KEPT: &str = "O que você mudar vale só até fechar o programa.";
pub const SETTINGS_WAIT_FOR_THE_FILE: &str = "O arquivo das configurações não pôde ser lido, e o que você mudar não é guardado. Quando a leitura funcionar, \
     o que está no arquivo entra no lugar do que você mudar agora. Só o projeto escolhido e o modo manual ficam.";
pub const STOP_ALL: &str = "Parar tudo";
pub const STOPPING: &str = "Parando...";
pub const MODE_EXPLAINED: &str = "Vale para os implementadores. No automático, o agente age sozinho e pergunta o que é arriscado. No \
     manual, ele pergunta antes de agir.";
pub const DISMISS: &str = "Fechar aviso";
pub const TRY_AGAIN: &str = "Tentar de novo";
pub const TAKE_OUT_OF_THE_LIST: &str = "Tirar da lista";
pub const ONLY_AFTER_THE_RUN: &str = "Só depois que a execução terminar.";

pub const REQUEST: &str = "Pedido";
pub const REQUEST_HINT: &str = "O que os agentes devem fazer?";
pub const START: &str = "Começar";
pub const REQUEST_IS_LOCKED: &str = "O pedido fica travado durante a execução.";

pub const DEFAULT_MODEL: &str = "Modelo padrão";
/// After the name of the agent, on a name plate.
pub const WITH_DEFAULT_MODEL: &str = "(padrão)";
/// On the plate of the room of the next one, with what a click on it does.
pub const FREE_ROOM: &str = "Sala livre";
pub const ADD_IMPLEMENTER: &str = "+ Implementador";
pub const ADD_REVIEWER: &str = "+ Revisor";
pub const CHANGE: &str = "Trocar";
/// Of somebody who waits for the work out of the office, with the room still dark.
pub const NOT_HERE_YET: &str = "Ainda não chegou";
pub const RENEWAL: &str = "Renovação";

pub const MESSAGES: &str = "Mensagens";
pub const ADJUSTMENTS: &str = "Ajustes";
pub const ENLARGE: &str = "Ampliar";
pub const REDUCE: &str = "Reduzir";
pub const CLOSE: &str = "Fechar";
pub const NO_MESSAGES: &str =
    "Ainda não há mensagens. O que este agente disser e fizer aparece aqui.";
pub const USED_A_TOOL: &str = "Usou uma ferramenta:";

// What comes before a file, a program or a site in a balloon, and what is said when it cannot be shown there.
pub const READING: &str = "Lendo";
pub const READING_A_FILE: &str = "Lendo um arquivo";
pub const READING_A_PAGE: &str = "Lendo uma página da internet";
pub const WRITING: &str = "Escrevendo";
pub const WRITING_A_FILE: &str = "Escrevendo um arquivo";
pub const EDITING: &str = "Editando";
pub const EDITING_A_FILE: &str = "Editando um arquivo";
pub const DELETING: &str = "Apagando";
pub const DELETING_A_FILE: &str = "Apagando um arquivo";
pub const MOVING: &str = "Movendo";
pub const MOVING_A_FILE: &str = "Movendo um arquivo";
pub const RUNNING: &str = "Rodando";
pub const RUNNING_A_COMMAND: &str = "Rodando um comando";
pub const SEARCHING: &str = "Procurando";
pub const SEARCHING_FOR_FILES: &str = "Procurando arquivos";
pub const SEARCHING_FOR_A_TEXT: &str = "Procurando um texto";
pub const SEARCHING_THE_WEB: &str = "Pesquisando na internet";
pub const FETCHING: &str = "Buscando";
pub const FETCHING_A_PAGE: &str = "Buscando uma página";
pub const ORGANIZING_THE_TASKS: &str = "Organizando as tarefas";
/// A tool that the program does not know.
pub const USING_A_TOOL: &str = "Usando uma ferramenta";

pub const ADJUSTMENTS_ARE_LOCKED: &str = "Os ajustes ficam travados durante a execução.";
pub const AGENT: &str = "Agente";
pub const MODEL: &str = "Modelo";
pub const MODEL_EXPLAINED: &str = "Vazio usa o modelo padrão do agente.";
pub const INSTRUCTIONS: &str = "Instruções";
pub const RESTORE_INSTRUCTIONS: &str = "Voltar ao texto original";
pub const GEMINI_ALWAYS_HAS_CONNECTORS: &str = "O Gemini sempre carrega os conectores da sua conta, que chegam a serviços externos. Não há como \
     desligar isso aqui.";

pub const CHECK: &str = "Conferência";
pub const CHECK_EXPLAINED: &str = "Aqui o BotBullpen só confere. Para instalar ou entrar nas contas, use “Preparar os programas”, nas \
     configurações.";
pub const CHECK_AGAIN: &str = "Conferir de novo";
pub const SEE_THE_REASON: &str = "Ver o motivo";
pub const GIT: &str = "Git";
pub const PROJECT_FOLDER: &str = "Pasta do projeto";
pub const VERSION: &str = "versão";
pub const CHECKING: &str = "Conferindo...";
pub const NOT_CHOSEN: &str = "Não escolhida";
pub const READY: &str = "Pronto";
pub const HAS_PROBLEM: &str = "Com problema";
pub const COULD_NOT_CHECK: &str = "Não deu para conferir";
pub const UNKNOWN_STOPS_NOTHING: &str = "Isso não impede uma execução.";
pub const THEN_CHECK_AGAIN: &str = "Depois, clique em “Conferir de novo”.";

/// What the user does about a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HowToRepair {
    /// Outside of the program.
    ByCopying {
        what: &'static str,
        /// The address of a page. The program never opens it.
        to_copy: &'static str,
    },
    InTheSettings,
    /// The introduction does it with a click.
    InTheIntroduction {
        what: &'static str,
    },
}

pub const CORRECT_THE_PATH: &str = "O caminho que está nas configurações não serve. Corrija o caminho, ou deixe o campo vazio para o \
     BotBullpen procurar sozinho.";
pub const OPEN_THE_SETTINGS: &str = "Abrir as configurações";

/// The button of the introduction when nobody unmarked a program, as it opens.
const INSTALL_IN_THE_INTRODUCTION: &str = "Não está instalado. O botão “Instalar tudo” fica em:";
const UPDATE_IN_THE_INTRODUCTION: &str = "A versão é antiga. O botão “Atualizar” fica em:";
const SIGN_IN_IN_THE_INTRODUCTION: &str = "Falta entrar na conta. O botão “Entrar” fica em:";
const INSTALL_BY_THE_PAGE: &str =
    "Instale pela página oficial. O endereço, para abrir no navegador:";
const UPDATE_BY_THE_PAGE: &str = "Esta versão não serve, e o BotBullpen ainda não atualiza este programa. A página \
     oficial explica como. O endereço, para abrir no navegador:";
const PAGE_OF_GEMINI: &str = "https://antigravity.google/docs/cli/install";
const PAGE_OF_CODEX: &str = "https://learn.chatgpt.com/docs/codex/cli";

pub const HOW_TO_INSTALL_GIT: HowToRepair =
    how_to_install("https://git-scm.com/downloads", CAN_INSTALL);

/// The page is only for the systems where the introduction does not install.
const fn how_to_install(page: &'static str, can_install: bool) -> HowToRepair {
    if can_install {
        HowToRepair::InTheIntroduction {
            what: INSTALL_IN_THE_INTRODUCTION,
        }
    } else {
        HowToRepair::ByCopying {
            what: INSTALL_BY_THE_PAGE,
            to_copy: page,
        }
    }
}

/// The pages are the ones of the official documentation of each program.
#[must_use]
pub fn how_to_repair_agent(kind: AgentKind, what: WhatToDo) -> HowToRepair {
    match (kind, what) {
        (_, WhatToDo::CorrectThePath) => HowToRepair::InTheSettings,
        (_, WhatToDo::SignIn) => HowToRepair::InTheIntroduction {
            what: SIGN_IN_IN_THE_INTRODUCTION,
        },
        (AgentKind::Claude, WhatToDo::Install) => {
            how_to_install("https://code.claude.com/docs/en/setup", CAN_INSTALL)
        }
        (AgentKind::Claude, WhatToDo::Update) => HowToRepair::InTheIntroduction {
            what: UPDATE_IN_THE_INTRODUCTION,
        },
        (AgentKind::Gemini, WhatToDo::Install) => how_to_install(PAGE_OF_GEMINI, CAN_INSTALL),
        (AgentKind::Codex, WhatToDo::Install) => how_to_install(PAGE_OF_CODEX, CAN_INSTALL),
        // The introduction only updates Claude. No version of Gemini is refused today.
        (AgentKind::Gemini, WhatToDo::Update) => HowToRepair::ByCopying {
            what: UPDATE_BY_THE_PAGE,
            to_copy: PAGE_OF_GEMINI,
        },
        (AgentKind::Codex, WhatToDo::Update) => HowToRepair::ByCopying {
            what: UPDATE_BY_THE_PAGE,
            to_copy: PAGE_OF_CODEX,
        },
        // Only Codex has this problem.
        (_, WhatToDo::SetUpTheSandbox) => HowToRepair::ByCopying {
            what: "Siga a página oficial da proteção do Codex no Windows. O endereço, para abrir no navegador:",
            to_copy: "https://learn.chatgpt.com/docs/windows/windows-sandbox",
        },
    }
}

#[must_use]
pub fn program_of(agent: &str) -> String {
    format!("Programa do {agent}")
}

#[must_use]
pub fn tested_version(version: &str) -> String {
    format!("O BotBullpen foi testado com a versão {version}.")
}

/// Until somebody runs it with a real account: see `docs/testes/codex-roteiro.md`.
pub const CODEX_IS_NOT_TESTED: &str = "O Codex ainda não foi testado com uma conta de verdade.";

/// A hook of the user is his own program, and may be there to protect him. So it stays on, and he has to know it.
pub const HOOKS_OF_CODEX: &str = "Um hook do seu próprio Codex, como o PermissionRequest, pode responder antes do BotBullpen e permitir um pedido \
     sem o seu clique. Isso só vale para quem implementa: quem orquestra ou revisa roda sem os seus hooks.";

#[must_use]
pub fn codex_versions(minimum: &str) -> String {
    format!(
        "{CODEX_IS_NOT_TESTED}\nVersões aceitas: da {minimum} em diante, menos as de teste (alpha e beta). \
         Ele só é preciso se alguém da equipe usar o Codex."
    )
}

pub const FIRST_RUN_TITLE: &str = "Enviar este projeto aos agentes?";
pub const ACCEPT_AND_START: &str = "Enviar e começar";
pub const CANCEL: &str = "Cancelar";
pub const CLOSE_TITLE: &str = "Fechar durante a execução?";
pub const CLOSE_EXPLAINED: &str =
    "Os agentes param antes de o programa fechar. Pode ficar trabalho pela metade no projeto.";
pub const STOP_AND_CLOSE: &str = "Parar e fechar";
pub const KEEP_RUNNING: &str = "Continuar a execução";
pub const CLOSING_TITLE: &str = "Fechando";
pub const CLOSING_EXPLAINED: &str =
    "Esperando os agentes pararem. Depois disso, o programa fecha sozinho.";
/// No agent works anymore, and the disk may be slow.
pub const SAVING_BEFORE_CLOSING: &str =
    "Guardando as suas configurações. Depois disso, o programa fecha sozinho.";
pub const FORCE_CLOSE_EXPLAINED: &str =
    "Está demorando. Se você fechar agora, as revisões que já terminaram se perdem.";
pub const GEMINI_MAY_GO_ON: &str =
    "O Gemini está trabalhando: o agy pode continuar essa conversa sozinho depois.";
pub const FORCE_CLOSE: &str = "Fechar mesmo assim";
pub const LEAVE_REJECTED_WORK_TITLE: &str = "Trocar de projeto?";
pub const LEAVE_REJECTED_WORK_EXPLAINED: &str = "O trabalho reprovado neste projeto não poderá mais ser corrigido por aqui. Os arquivos ficam como estão.";
pub const CHANGE_PROJECT: &str = "Trocar mesmo assim";
pub const KEEP_PROJECT: &str = "Continuar neste";

/// The title of the list of what changed without its content in the diff.
pub const NOT_SHOWN_TITLE: &str = "Mudou e nenhum revisor viu o conteúdo:";
/// The title of the list of what changed in Git.
pub const GIT_CHANGES_TITLE: &str = "Mudou no Git durante a execução, por você ou por um agente:";

/// Beside the changes in Git, when one of them is a setting that may run a command.
pub const CHECK_BEFORE_USING_GIT: &str = "Confira antes de usar o Git.";
/// Before each name of a list, in a column where only the program writes.
pub const BULLET: &str = "•";
/// An empty list, only when it is known that nothing is missing.
pub const NOTHING: &str = "Nada.";
/// An empty list, in any other case.
pub const LIST_IS_NOT_KNOWN: &str = "Não dá para saber.";

pub const DIFF: &str = "Diff";
pub const PLAN: &str = "Plano";
pub const REVIEWS: &str = "Revisões";
pub const ANSWERS_OF_THE_IMPLEMENTERS: &str = "Resumo";
pub const COPY: &str = "Copiar";
pub const COPIED: &str = "Copiado";
pub const SAVED: &str = "Salvo";
pub const OPEN_RECORD_FOLDER: &str = "Abrir a pasta do registro";
pub const SEE_RESULT: &str = "Ver resultado";
pub const WHAT_HAPPENED: &str = "O que aconteceu";
/// Told about a text of the result where the program put a code. The same letters may also be of the text itself.
pub const TEXT_HAS_CODES: &str = "O programa pôs \\u{...} no lugar do que não se vê ou engana.";
pub const ANSWER_WITHOUT_TEXT: &str = "A resposta veio sem texto.";
pub(crate) const RECORD_FOLDER_DID_NOT_OPEN: &str =
    "Não deu para abrir a pasta do registro. Ela pode ter sido apagada, movida ou trocada:";

pub const CORRECT: &str = "Mandar corrigir";
pub const GIVE_UP_CORRECTION: &str = "Desistir da correção";
pub const CORRECTION_IS_IN_THE_BAR: &str =
    "Confira o que corrigir na barra de baixo e clique em Começar.";
pub const FIRST_REQUEST: &str = "Pedido original";
pub const WHAT_TO_CORRECT: &str = "O que corrigir";
/// The correction is reviewed with everything that changed since the first request.
pub const EDITS_ARE_ALSO_IN_THE_DIFF: &str =
    "O que você editou entre as execuções também entra no diff.";

/// Told when the approval was delivered and the agent did not wait for it anymore.
pub const ANSWER_CAME_TOO_LATE: &str = "A resposta chegou tarde: nada foi permitido.";
/// Told before a request whose review does not cover work that was rejected before, and again in its
/// result. It is not known whether that work is still in the project.
pub const REJECTED_WORK_IS_LEFT_OUT: &str = "O trabalho reprovado antes não entra na revisão deste pedido. Confira se ele ainda está no \
     projeto.";

pub(crate) const REJECTED_WORK_STAYS: &str = "O trabalho reprovado continua no projeto.";
pub(crate) const HALF_DONE_WORK: &str = "Pode haver trabalho pela metade no projeto.";
pub(crate) const APPROVAL_COVERS_THE_DIFF: &str =
    "A aprovação vale só para o diff. O que nenhum revisor viu está nas listas abaixo.";
pub(crate) const REJECTION_IS_EXPLAINED: &str = "Os motivos estão na aba Revisões.";
pub(crate) const WORK_WITHOUT_REVIEW: &str = "O trabalho dos agentes está no projeto, sem revisão.";
pub(crate) const EMPTY_DIFF: &str = "Não há diff do projeto, então não houve revisão. A última resposta do implementador pode dizer \
     por quê.";
pub(crate) const STOPPED_BEFORE_THE_END: &str = "A execução foi parada antes do fim.";
pub(crate) const RESULT_OF_ANOTHER_PROJECT: &str = "Este resultado é do projeto:";
/// The record may not have been written, so it only says where to look.
pub(crate) const EVIDENCE_WAS_CUT: &str = "Um dos textos nas abas é grande demais e aparece cortado. Procure o texto inteiro na pasta do \
     registro.";
pub(crate) const ANSWER_WAS_CUT: &str = "A resposta de um implementador é grande demais e aparece cortada. O registro não guarda as \
     respostas dos implementadores.";
pub(crate) const OUTCOME_WAS_CUT: &str =
    "Um dos textos deste resultado é grande demais e aparece cortado.";
pub(crate) const REASON: &str = "Motivo: ";

pub(crate) const ENTRY_WAS_CUT: &str = "O texto acima era grande demais e foi cortado.";
pub(crate) const STARTED: &str = "Começou.";
pub(crate) const STARTED_WITH_MODEL: &str = "Começou. Modelo:";
pub(crate) const FINISHED: &str = "Terminou.";
pub(crate) const FAILED: &str = "Falhou: ";
pub(crate) const NOTICE: &str = "Aviso: ";
pub(crate) const NO_AUTOMATIC_MODE: &str =
    "O modo automático não está disponível: o agente vai pedir permissão antes de agir.";
pub(crate) const TOOL_BLOCKED: &str = "Uma ferramenta foi bloqueada:";

pub(crate) const ASKED_PERMISSION: &str = "Pediu permissão para usar uma ferramenta:";
/// It does not say that the tool was allowed, because the agent may not have waited for the answer.
pub(crate) const APPROVAL_SENT: &str = "Resposta enviada: permitir.";
pub(crate) const DENIED: &str = "Negado por você.";
pub(crate) const DENIED_BY_THE_STOP: &str = "Negado, porque a execução está parando.";

pub(crate) const SETTINGS_WERE_BROKEN: &str = "O arquivo das suas configurações estava estragado. Tudo voltou ao padrão: confira a equipe, que \
     está no modo automático. O arquivo antigo ficou guardado em:";
pub(crate) const SETTINGS_WERE_BROKEN_WITHOUT_A_COPY: &str = "O arquivo das suas configurações está estragado. Tudo voltou ao padrão: confira a equipe, que está \
     no modo automático. Se não der para tirar o arquivo do caminho, nada do que você mudar será guardado.";
pub(crate) const SETTINGS_ARE_UNREADABLE: &str = "Não deu para ler as suas configurações. Outro programa pode estar usando o arquivo. Tudo está no \
     padrão, com o modo automático, e nada é guardado até a leitura funcionar. Quando ela funcionar, o \
     que está no arquivo entra no lugar do que você mudar agora. Só o projeto escolhido e o modo manual ficam.";
pub(crate) const SETTINGS_ARE_OF_A_NEWER_VERSION: &str = "As suas configurações são de uma versão mais nova do BotBullpen, e o arquivo fica como está. Tudo \
     está no padrão, com o modo automático, e nada do que você mudar aqui será guardado.";
/// The ones about a file that is found this way after the user already chose something in the window.
pub(crate) const SETTINGS_ARE_GONE: &str = "O arquivo das suas configurações não está mais lá. O que está nesta janela continua valendo e será guardado \
     em um arquivo novo. Confira a equipe e o modo.";
pub(crate) const SETTINGS_BROKE_WHILE_OPEN: &str = "O arquivo das suas configurações está estragado. O que está nesta janela continua valendo e será guardado \
     em um arquivo novo. Confira a equipe e o modo. O arquivo antigo ficou em:";
pub(crate) const SETTINGS_BROKE_WHILE_OPEN_WITHOUT_A_COPY: &str = "O arquivo das suas configurações está estragado. O que está nesta janela continua valendo. Se não der para \
     tirar o arquivo do caminho, nada disso será guardado.";
pub(crate) const SETTINGS_ARE_OF_A_NEWER_VERSION_NOW: &str = "As configurações guardadas agora são de uma versão mais nova do BotBullpen, e o arquivo fica como está. O \
     que está nesta janela continua valendo, mas só até você fechar o programa.";
pub(crate) const NO_DATA_FOLDER: &str = "O sistema não disse onde fica a sua pasta de dados. Nada do que você mudar aqui será guardado.";
pub(crate) const SETTINGS_WERE_NOT_SAVED: &str = "Não deu para guardar as suas configurações. Se você fechar agora, o que mudou se perde. O motivo:";

pub(crate) const PROJECT_DID_NOT_OPEN: &str = "Este projeto não abriu: ";
pub(crate) const PROJECT_IS_NOT_KEPT: &str = "O caminho deste projeto tem caracteres que não dá para guardar. Ele vale só até você fechar o \
     programa:";
pub(crate) const COULD_NOT_START: &str = "Não deu para começar: ";

/// `Implementador 1`, to start a line.
#[must_use]
pub fn role_title(role: Role) -> String {
    capitalized(&role_name(role))
}

/// To start a line.
#[must_use]
pub fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// How many things a list has.
#[must_use]
pub fn count_of_items(count: usize) -> String {
    let noun = if count == 1 { "item" } else { "itens" };
    format!("{} {noun}.", grouped(count))
}

/// The state of a desk. The time of a renewal is not in it.
#[must_use]
pub fn desk_status(status: &DeskStatus) -> &'static str {
    match status {
        DeskStatus::Waiting => "Esperando",
        DeskStatus::Working => "Trabalhando",
        DeskStatus::NeedsYou => "Precisa de você",
        DeskStatus::Finished => "Terminou",
        DeskStatus::Failed => "Falhou",
        DeskStatus::Stopped => "Parado",
        DeskStatus::LimitReached { .. } => "Limite esgotado",
    }
}

#[must_use]
pub fn outcome_title(kind: OutcomeKind) -> &'static str {
    match kind {
        OutcomeKind::Approved => "Aprovado",
        OutcomeKind::Rejected => "Reprovado",
        OutcomeKind::NotReviewed => "Não foi revisado",
        OutcomeKind::NothingChanged => "Nada mudou",
        OutcomeKind::Failed => "Falhou",
        OutcomeKind::Stopped => "Parado",
    }
}

/// The name of a reviewer and what it decided, above its answer.
#[must_use]
pub fn verdict_title(reviewer: usize, verdict: Verdict) -> String {
    let name = role_title(Role::Reviewer(reviewer));
    match verdict {
        Verdict::Approved => format!("✔ {name}: APROVADO"),
        Verdict::Rejected => format!("✖ {name}: REPROVADO"),
        Verdict::Missing => format!("⚠ {name}: sem veredito"),
    }
}

#[must_use]
pub fn did_not_answer(role: Role) -> String {
    format!("⚠ O {} não respondeu.", role_name(role))
}

/// Why a tab of the result has nothing.
#[must_use]
pub fn why_tab_is_empty(tab: ResultTab, kind: OutcomeKind) -> String {
    const SEE_REASON: &str = "O motivo está no alto deste painel.";
    let missing = match tab {
        ResultTab::Diff => "Não há diff",
        ResultTab::Plan => "Não há plano",
        ResultTab::Reviews => "Não há revisões",
        ResultTab::Summary => "Não há resposta de um implementador",
    };
    match (kind, tab) {
        (OutcomeKind::Stopped, _) => format!("{missing}: a execução foi parada."),
        (OutcomeKind::Failed, _) => format!("{missing}: a execução falhou. {SEE_REASON}"),
        (OutcomeKind::NotReviewed, ResultTab::Reviews) => {
            format!("Nenhum revisor respondeu. {SEE_REASON}")
        }
        (OutcomeKind::NotReviewed, _) => format!("{missing}. {SEE_REASON}"),
        (OutcomeKind::NothingChanged, ResultTab::Diff) => {
            format!("{missing}: não houve mudança que ele mostre. Veja também as listas acima.")
        }
        (OutcomeKind::NothingChanged, ResultTab::Reviews) => {
            format!("{missing}: sem diff, não há o que revisar.")
        }
        // A run that got so far always has them.
        (
            OutcomeKind::Approved | OutcomeKind::Rejected | OutcomeKind::NothingChanged,
            ResultTab::Diff | ResultTab::Plan | ResultTab::Reviews | ResultTab::Summary,
        ) => format!("{missing}."),
    }
}

/// What the screen says beside the lists of what nobody reviewed, when an empty one does not mean that nothing
/// changed.
#[must_use]
pub fn lists_warning(lists: ListsState) -> Option<&'static str> {
    match lists {
        ListsState::Complete => None,
        ListsState::MayBeIncomplete => {
            Some("Estas listas podem estar incompletas: pode haver mudanças que elas não mostram.")
        }
        ListsState::NotMade => {
            Some("Não há listas do que mudou: a execução terminou antes do fim.")
        }
    }
}

/// Why "Começar" did nothing, and what to do about it.
#[must_use]
pub fn start_refusal(refusal: &StartRefusal) -> CleanMessage {
    let not_ready = |name: &str| {
        CleanMessage::program(format!(
            "O {name} não está pronto. Veja o motivo na conferência e, depois de resolver, confira de \
             novo."
        ))
    };
    match refusal {
        StartRefusal::NoProject => CleanMessage::program("Escolha a pasta do projeto."),
        StartRefusal::ChoosingProject => {
            CleanMessage::program("A escolha da pasta do projeto ainda não terminou.")
        }
        StartRefusal::EmptyRequest => CleanMessage::program("Escreva o pedido."),
        StartRefusal::AlreadyRunning => {
            CleanMessage::program("Já há uma execução. Espere ela terminar.")
        }
        StartRefusal::Installing => {
            CleanMessage::program("Há uma instalação em andamento. Espere ela terminar.")
        }
        StartRefusal::Closing => CleanMessage::program(SAVING_BEFORE_CLOSING),
        StartRefusal::InvalidTeam(error) => {
            CleanMessage::of_settings_error(error).after("Confira a equipe: ")
        }
        // The reasons that refuse a start have no quote, so what to do can come after them.
        StartRefusal::ProjectWithProblem(reason) => reason
            .clone()
            .after("O projeto não serve: ")
            .before(" Corrija a pasta e escolha-a de novo."),
        StartRefusal::ProgramWithProblem(kind) => not_ready(agent_name(*kind)),
        StartRefusal::GitWithProblem => not_ready("Git"),
        StartRefusal::NeedsNotice => CleanMessage::program(
            "O pedido, o plano e as mudanças nos arquivos são enviados aos serviços dos agentes. \
             Confirme antes da primeira execução neste projeto.",
        ),
    }
}

#[must_use]
pub fn mode_name(mode: AgentMode) -> &'static str {
    match mode {
        AgentMode::Automatic => "Automático",
        AgentMode::Manual => "Manual",
    }
}

fn window_name(kind: WindowKind) -> &'static str {
    match kind {
        WindowKind::FiveHour => "5 h",
        WindowKind::Weekly => "semana",
    }
}

/// How much of each usage limit is gone: `5 h 40%, semana 22%`.
#[must_use]
pub fn limits_text(windows: &[QuotaWindow]) -> String {
    if windows.is_empty() {
        return NOT_INFORMED.to_owned();
    }
    windows
        .iter()
        .map(|window| format!("{} {}%", window_name(window.kind), window.used_percent))
        .collect::<Vec<_>>()
        .join(", ")
}

/// When each usage limit renews, one in each line.
#[must_use]
pub fn renewals_text(windows: &[QuotaWindow], zone: &TimeZone, now: Timestamp) -> String {
    if windows.is_empty() {
        return "O agente só conta os limites da conta depois que começa a trabalhar.".to_owned();
    }
    windows
        .iter()
        .map(|window| {
            let renewal = renewal_text(window.resets_at.as_ref(), zone, now);
            format!("Renovação ({}): {renewal}", window_name(window.kind))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[must_use]
pub fn choose_another_agent(role: Role) -> String {
    format!("Escolher outro agente para o {}", role_name(role))
}

pub const ALLOW: &str = "Permitir";
pub const DENY: &str = "Negar";
pub const REQUEST_DETAILS: &str = "O que o agente quer fazer";
pub const NO_DETAILS: &str = "O agente não disse mais nada sobre esta ação.";
pub const REQUEST_HAS_CODES: &str = "O programa troca por \\u{...} ou ¬ o que não se vê ou engana.";
/// Beside the rows of a request, where a line that is too long goes on in the next row. An agent cannot write it: it
/// would become a code, as every character out of the strict list.
pub const BROKEN_ROW: &str = "↩";
pub const WHAT_A_BROKEN_ROW_IS: &str = " a linha continua embaixo";
pub const GEMINI_STOPS_AT_A_DENIAL: &str = "O Gemini costuma parar no primeiro “não”.";
pub const MAY_RUN_UNPROTECTED: &str = "Se você permitir, o comando pode rodar fora da proteção do Codex: pode mexer em \
                                       qualquer pasta sua e usar a internet.";
pub const END_OF_THE_REQUEST: &str = "O texto acaba aqui.";

#[must_use]
pub fn asks_for_permission(role: Role) -> String {
    format!("✋ {} pede permissão", role_title(role))
}

#[must_use]
pub fn wants_to_use(agent: AgentKind) -> String {
    format!("O {} quer usar:", agent_name(agent))
}

/// Only the oldest request is on the screen.
#[must_use]
pub fn place_in_the_queue(waiting: usize) -> String {
    format!("1 de {waiting}")
}

/// Above the details, when the name of the tool is with them.
#[must_use]
pub fn tool_name_is_in_the_text(lines: usize) -> String {
    format!("Nome comprido: são as {lines} primeiras linhas do texto abaixo.")
}

/// What is below the part of a request that can be seen. `is_new` when the user did not see its end yet.
#[must_use]
pub fn more_of_the_request(lines: usize, is_new: bool) -> String {
    let noun = if lines == 1 { "linha" } else { "linhas" };
    let more = format!("▼ Mais {} {noun} abaixo.", grouped(lines));
    if is_new {
        format!("{more} Vá até o fim para permitir.")
    } else {
        more
    }
}

/// With the dots of Portuguese: `23.301`.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    grouped
}

const DOES_NOT_FIT: &str = "O pedido não cabe na janela.";

/// In the place of a request that has no space, with only what helps now.
#[must_use]
pub fn how_to_make_it_fit(has_notice: bool, is_zoomed: bool) -> String {
    let mut ways = vec!["aumente a janela"];
    if has_notice {
        ways.push("feche o aviso do alto");
    }
    if is_zoomed {
        ways.push("diminua o zoom (Ctrl e -)");
    }
    let ways = ways.join(" ou ");
    format!("{DOES_NOT_FIT} Para ver tudo e poder permitir, {ways}.")
}

/// What the disabled button says about itself. `None` when it is enabled.
#[must_use]
pub fn why_not_allow(when: WhenToAllow) -> Option<&'static str> {
    match when {
        WhenToAllow::Now => None,
        WhenToAllow::At(_) => Some("Um instante: o pedido acabou de aparecer."),
        WhenToAllow::WhenItFits => Some(DOES_NOT_FIT),
        WhenToAllow::AfterItsEnd => Some("Primeiro veja o texto até o fim."),
        WhenToAllow::WhenVisible => {
            Some("A janela precisa estar em uso, sem outra pergunta aberta.")
        }
    }
}

/// The same agent on both sides of a review.
#[must_use]
pub fn implements_and_reviews(agent: AgentKind) -> String {
    format!(
        "O {} implementa e revisa nesta equipe. Com agentes diferentes, um confere o trabalho do outro.",
        agent_name(agent)
    )
}

#[must_use]
pub fn remove_role(role: Role) -> String {
    format!("Remover o {}", role_name(role))
}

/// Why the last one of a kind has no button to remove it.
#[must_use]
pub fn last_of_its_kind(role: Role) -> Option<&'static str> {
    match role {
        Role::Orchestrator => None,
        Role::Implementer(_) => Some("A equipe precisa de pelo menos um implementador."),
        Role::Reviewer(_) => Some("A equipe precisa de pelo menos um revisor."),
    }
}

/// The first line of the messages, when the oldest ones are not there anymore.
#[must_use]
pub fn older_messages_left_out(count: usize) -> String {
    match count {
        1 => "A mensagem mais antiga saiu desta lista.".to_owned(),
        _ => format!("As {count} mensagens mais antigas saíram desta lista."),
    }
}

/// The question before the first run in a project. It names the services, which are the ones of the team.
#[must_use]
pub fn first_run_notice(agents: &[AgentKind]) -> String {
    let names: Vec<&str> = agents.iter().map(|kind| agent_name(*kind)).collect();
    format!(
        "O pedido, o plano e as mudanças nos arquivos são enviados aos serviços dos agentes da equipe: {}.",
        names.join(" e ")
    )
}

#[must_use]
pub fn more_notices(count: usize) -> String {
    match count {
        1 => "mais 1 aviso".to_owned(),
        _ => format!("mais {count} avisos"),
    }
}

/// When a usage limit renews, in the time zone of the computer: `28/12 às 11:25`.
///
/// The time comes from an agent. What is not a valid time is told as unknown, never as another date. The year
/// appears only when it is not the current one, so that an absurd date does not pass for a near one.
#[must_use]
pub fn renewal_text(time: Option<&ResetTime>, zone: &TimeZone, now: Timestamp) -> String {
    let Some(renewal) = Renewal::of(time, zone, now) else {
        return RENEWAL_NOT_INFORMED.to_owned();
    };
    let Renewal { date, hour, .. } = &renewal;
    if renewal.is_over {
        format!("{date} às {hour}, já passou")
    } else {
        format!("{date} às {hour}")
    }
}

/// The same in short lines, for a name plate, below `Limite esgotado`. Only one that is over needs a second line.
///
/// There is no space for a year and an hour together. A date of the next weeks needs no year, also after the new one
/// begins, and nobody waits for the hour of a date that is far away.
#[must_use]
pub fn renewal_lines(time: Option<&ResetTime>, zone: &TimeZone, now: Timestamp) -> Vec<String> {
    let Some(renewal) = Renewal::of(time, zone, now) else {
        return vec!["sem previsão".to_owned()];
    };
    let until = if renewal.is_in_another_year && !renewal.is_near {
        format!("até {}", renewal.date)
    } else {
        format!("até {}, {}", renewal.day, renewal.hour)
    };
    let mut lines = vec![until];
    if renewal.is_over {
        lines.push("já passou".to_owned());
    }
    lines
}

/// More than any limit of the agents lasts.
const FEW_WEEKS: SignedDuration = SignedDuration::from_hours(30 * 24);

struct Renewal {
    /// With the year only when it is not the current one.
    date: String,
    /// Never with the year.
    day: String,
    hour: String,
    is_in_another_year: bool,
    /// Before or after now.
    is_near: bool,
    is_over: bool,
}

impl Renewal {
    fn of(time: Option<&ResetTime>, zone: &TimeZone, now: Timestamp) -> Option<Self> {
        let moment = time.and_then(moment)?;
        let time = moment.to_zoned_datetime(zone.clone());
        let is_in_another_year = time.year() != now.to_zoned_datetime(zone.clone()).year();
        let day = time.strftime("%d/%m").to_string();
        let date = if is_in_another_year {
            time.strftime("%d/%m/%Y").to_string()
        } else {
            day.clone()
        };
        Some(Self {
            date,
            day,
            hour: time.strftime("%H:%M").to_string(),
            is_in_another_year,
            is_near: moment.duration_since(now).abs() <= FEW_WEEKS,
            is_over: moment <= now,
        })
    }
}

/// A request that nobody answered and that left the screen.
pub(crate) fn request_expired(role: Role) -> String {
    format!(
        "O pedido de permissão do {} não espera mais uma resposta: nada foi permitido.",
        role_name(role)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_nothing_can_be_installed_the_address_of_the_page_stays() {
        let page = "https://example.com";
        let by_the_page = HowToRepair::ByCopying {
            what: INSTALL_BY_THE_PAGE,
            to_copy: page,
        };
        assert_eq!(how_to_install(page, false), by_the_page);
    }

    #[test]
    fn a_role_starts_a_line_with_a_capital_letter() {
        assert_eq!(role_title(Role::Orchestrator), "Orquestrador");
        assert_eq!(role_title(Role::Reviewer(2)), "Revisor 2");
    }

    /// 25/12/2026, 09:00 in São Paulo.
    const NOW: &str = "2026-12-25T12:00:00Z";

    fn renewal(time: Option<&ResetTime>) -> String {
        let zone = TimeZone::get("America/Sao_Paulo").unwrap();
        renewal_text(time, &zone, NOW.parse().unwrap())
    }

    fn iso(time: &str) -> ResetTime {
        ResetTime::Iso8601(time.to_owned())
    }

    #[test]
    fn a_renewal_on_a_plate_has_the_date_and_the_hour() {
        let zone = TimeZone::get("America/Sao_Paulo").unwrap();
        let lines = |time: Option<&ResetTime>| renewal_lines(time, &zone, NOW.parse().unwrap());
        for (time, expected) in [
            ("2026-12-28T14:25:38Z", vec!["até 28/12, 11:25"]),
            ("2027-01-02T14:25:38Z", vec!["até 02/01, 11:25"]),
            (
                "2026-01-02T14:25:38Z",
                vec!["até 02/01, 11:25", "já passou"],
            ),
            ("2027-03-02T14:25:38Z", vec!["até 02/03/2027"]),
            ("2127-01-02T14:25:38Z", vec!["até 02/01/2127"]),
            ("2025-12-31T14:25:38Z", vec!["até 31/12/2025", "já passou"]),
        ] {
            assert_eq!(lines(Some(&iso(time))), expected, "{time}");
        }
        assert_eq!(lines(None), ["sem previsão"]);
    }

    #[test]
    fn a_renewal_is_told_in_the_time_of_the_computer() {
        assert_eq!(
            renewal(Some(&iso("2026-12-28T14:25:38Z"))),
            "28/12 às 11:25"
        );
        // The same moment.
        let seconds = ResetTime::UnixSeconds(1_798_467_938);
        assert_eq!(renewal(Some(&seconds)), "28/12 às 11:25");
        // It is still the day before in São Paulo.
        assert_eq!(
            renewal(Some(&iso("2026-12-28T01:05:00Z"))),
            "27/12 às 22:05"
        );
    }

    #[test]
    fn a_renewal_in_another_year_tells_the_year() {
        assert_eq!(
            renewal(Some(&iso("2027-01-01T12:00:00Z"))),
            "01/01/2027 às 09:00"
        );
    }

    #[test]
    fn a_renewal_that_passed_is_not_told_as_if_it_would_come() {
        assert_eq!(
            renewal(Some(&iso("2026-12-25T11:59:00Z"))),
            "25/12 às 08:59, já passou"
        );
    }

    #[test]
    fn a_renewal_that_is_missing_or_invalid_is_not_a_date() {
        assert_eq!(renewal(None), "não informada");
        for time in [
            iso(""),
            iso("amanhã"),
            iso("2026-13-45T99:00:00Z"),
            // Without a zone, nobody knows which moment it is.
            iso("2026-12-28T14:25:38"),
            ResetTime::UnixSeconds(u64::MAX),
        ] {
            assert_eq!(renewal(Some(&time)), "não informada");
        }
    }

    fn limit(kind: WindowKind, used_percent: u8, resets_at: Option<ResetTime>) -> QuotaWindow {
        QuotaWindow {
            kind,
            used_percent,
            resets_at,
        }
    }

    #[test]
    fn the_limits_tell_what_is_gone_and_when_it_renews() {
        let limits = [
            limit(WindowKind::FiveHour, 40, Some(iso("2026-12-25T15:30:00Z"))),
            limit(WindowKind::Weekly, 22, None),
        ];
        assert_eq!(limits_text(&limits), "5 h 40%, semana 22%");
        let zone = TimeZone::get("America/Sao_Paulo").unwrap();
        assert_eq!(
            renewals_text(&limits, &zone, NOW.parse().unwrap()),
            "Renovação (5 h): 25/12 às 12:30\nRenovação (semana): não informada"
        );
    }

    /// Zero would say that nothing was used.
    #[test]
    fn unknown_limits_are_not_zero() {
        assert_eq!(limits_text(&[]), "não informado");
    }

    #[test]
    fn only_an_approval_has_its_title() {
        for kind in [
            OutcomeKind::Rejected,
            OutcomeKind::NotReviewed,
            OutcomeKind::NothingChanged,
            OutcomeKind::Failed,
            OutcomeKind::Stopped,
        ] {
            assert!(!outcome_title(kind).to_lowercase().contains("aprovado"));
        }
    }
}
