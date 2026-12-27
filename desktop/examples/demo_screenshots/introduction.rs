//! The steps of `--introduction-pictures`: the whole introduction, with the invented computer of
//! [`demo_setup`](crate::demo_setup).

use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowCloseRequested};
use botbullpen::agent_installation::{SetupProgram, recipe_of};
use botbullpen_desktop::office_state::{
    InstallProgress, Introduction, IntroductionStep, OfficeState, SignInProgress,
};
use botbullpen_desktop::screen::UserAction;

use super::{Step, act};
use crate::demo_setup::find_what_is_rare;

pub(super) fn steps() -> Vec<Step> {
    let mut steps = steps_of_the_programs();
    steps.extend(steps_of_the_installation());
    steps.extend(steps_of_the_sign_in());
    steps.extend(steps_of_what_is_rare());
    steps
}

fn steps_of_the_programs() -> Vec<Step> {
    vec![
        Step {
            name: "introducao-01-boas-vindas",
            begin: |_| {},
            is_ready: |_| true,
        },
        Step {
            name: "introducao-02-conferindo",
            begin: |world| act(world, UserAction::ContinueIntroduction),
            is_ready: |office| is_at(office, IntroductionStep::Programs),
        },
        Step {
            name: "introducao-03-um-antigo-e-dois-faltando",
            begin: |_| {},
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-04-um-desmarcado-e-pagina-que-nao-abriu",
            begin: |world| {
                act(world, UserAction::MarkProgram(SetupProgram::Codex, false));
                let page = recipe_of(SetupProgram::Claude).page;
                act(world, UserAction::OpenOfficialPage(page));
            },
            is_ready: |office| {
                is_true(office, |introduction| {
                    introduction.page_not_opened().is_some()
                })
            },
        },
        Step {
            name: "introducao-05-atualizando",
            begin: |world| act(world, UserAction::UpdateProgram(SetupProgram::Claude)),
            is_ready: |office| {
                install_of(office, SetupProgram::Claude, InstallProgress::Installing)
            },
        },
        Step {
            name: "introducao-06-atualizado",
            begin: |_| {},
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-07-falta-instalar",
            begin: |world| {
                act(world, UserAction::ContinueIntroduction);
                act(world, UserAction::MarkProgram(SetupProgram::Codex, true));
            },
            is_ready: |office| is_at(office, IntroductionStep::Programs),
        },
    ]
}

fn steps_of_the_installation() -> Vec<Step> {
    vec![
        Step {
            name: "introducao-08-instalando",
            begin: |world| act(world, UserAction::InstallPrograms),
            is_ready: |office| {
                install_of(
                    office,
                    SetupProgram::Antigravity,
                    InstallProgress::Installing,
                )
            },
        },
        Step {
            name: "introducao-09-escritorio-durante-a-instalacao",
            begin: |world| act(world, UserAction::LeaveIntroduction),
            is_ready: |_| true,
        },
        Step {
            name: "introducao-10-fechar-no-meio",
            begin: |world| {
                act(world, UserAction::PreparePrograms);
                let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
                if let Ok(window) = windows.single(world) {
                    world.write_message(WindowCloseRequested { window });
                }
            },
            is_ready: |_| true,
        },
        Step {
            name: "introducao-11-dois-falharam",
            begin: |world| act(world, UserAction::DismissDialog),
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-12-cancelado",
            begin: |world| {
                act(world, UserAction::InstallAgain(SetupProgram::Codex));
                act(world, UserAction::CancelInstallation);
            },
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-13-arquivo-trocado",
            begin: |world| act(world, UserAction::ReplaceProgram(SetupProgram::Antigravity)),
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-14-tudo-instalado",
            begin: |world| act(world, UserAction::InstallAgain(SetupProgram::Codex)),
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
    ]
}

fn steps_of_the_sign_in() -> Vec<Step> {
    vec![
        Step {
            name: "introducao-15-entrar",
            begin: |world| act(world, UserAction::ContinueIntroduction),
            is_ready: |office| is_at(office, IntroductionStep::SignIn),
        },
        Step {
            name: "introducao-16-login-que-nao-abriu",
            begin: |world| act(world, UserAction::SignIn(SetupProgram::Codex)),
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Codex) == Some(SignInProgress::DidNotOpen)
            },
        },
        Step {
            name: "introducao-17-login-que-nao-abriu-de-novo",
            begin: |world| act(world, UserAction::SignIn(SetupProgram::Codex)),
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Codex) == Some(SignInProgress::DidNotOpenAgain)
            },
        },
        Step {
            name: "introducao-18-janela-do-login",
            begin: |world| act(world, UserAction::SignIn(SetupProgram::Antigravity)),
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Antigravity) == Some(SignInProgress::InTheWindow)
            },
        },
        Step {
            name: "introducao-19-fechou-sem-entrar",
            begin: |_| {},
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Antigravity)
                    == Some(SignInProgress::ClosedWithoutSession)
            },
        },
        Step {
            name: "introducao-20-um-pulado",
            begin: |world| {
                act(world, UserAction::SkipSignIn(SetupProgram::Codex));
                act(world, UserAction::SignIn(SetupProgram::Claude));
            },
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Claude) == Some(SignInProgress::NotAsked)
                    && !office.is_waiting_for_a_sign_in()
            },
        },
        Step {
            name: "introducao-21-fim-com-algo-faltando",
            begin: |world| act(world, UserAction::ContinueIntroduction),
            is_ready: |office| is_at(office, IntroductionStep::End),
        },
        Step {
            name: "introducao-22-de-novo-pelas-configuracoes",
            begin: |world| act(world, UserAction::PreparePrograms),
            is_ready: |office| {
                is_true(office, |introduction| {
                    !introduction.is_installing() && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-23-entrar-no-que-faltava",
            begin: |world| act(world, UserAction::ContinueIntroduction),
            is_ready: |office| is_at(office, IntroductionStep::SignIn),
        },
        Step {
            name: "introducao-24-um-entrou",
            begin: |world| act(world, UserAction::SignIn(SetupProgram::Antigravity)),
            is_ready: |office| {
                sign_in_of(office, SetupProgram::Antigravity) == Some(SignInProgress::NotAsked)
            },
        },
        Step {
            name: "introducao-25-tudo-pronto",
            begin: |world| act(world, UserAction::SignIn(SetupProgram::Codex)),
            is_ready: |office| is_at(office, IntroductionStep::End),
        },
    ]
}

fn steps_of_what_is_rare() -> Vec<Step> {
    vec![
        Step {
            name: "introducao-26-casos-raros",
            begin: |world| {
                find_what_is_rare();
                act(world, UserAction::PreparePrograms);
            },
            is_ready: |office| {
                is_true(office, |introduction| {
                    introduction.step() == IntroductionStep::Programs && !introduction.is_checking()
                })
            },
        },
        Step {
            name: "introducao-27-entrar-sem-saber-a-versao",
            begin: |world| act(world, UserAction::ContinueIntroduction),
            is_ready: |office| is_at(office, IntroductionStep::SignIn),
        },
        Step {
            name: "introducao-28-fim-sem-saber-a-versao",
            begin: |world| act(world, UserAction::SkipSignIn(SetupProgram::Claude)),
            is_ready: |office| is_at(office, IntroductionStep::End),
        },
    ]
}

fn is_true(office: &OfficeState, what: impl Fn(&Introduction) -> bool) -> bool {
    office.introduction().is_some_and(what)
}

fn is_at(office: &OfficeState, step: IntroductionStep) -> bool {
    is_true(office, |introduction| introduction.step() == step)
}

fn install_of(office: &OfficeState, program: SetupProgram, wanted: InstallProgress) -> bool {
    is_true(office, |introduction| {
        let mut rows = introduction.rows().iter();
        rows.any(|row| row.program == program && row.install == wanted)
    })
}

fn sign_in_of(office: &OfficeState, program: SetupProgram) -> Option<SignInProgress> {
    let mut rows = office.introduction()?.rows().iter();
    Some(rows.find(|row| row.program == program)?.sign_in)
}
