use crate::picker::{self, PreviewArgs};
use crate::process::CommandOutput;
use crate::runtime::Runtime;
use crate::{diagnose, helper, navigation, plugin_switch, project, sidecar};
use std::path::Path;
use std::process::ExitCode;

pub fn run(raw_args: Vec<String>) -> ExitCode {
    exit(CliCommand::parse(raw_args).and_then(CliCommand::execute))
}

enum CliCommand {
    Toggle,
    ContextToggleRun,
    Navigate {
        target_json: String,
    },
    RecordCurrent {
        reason: String,
    },
    Repo,
    RepoTo {
        repo: String,
    },
    ProjectsJson,
    AutoProject,
    ReloadProjects,
    Diagnose,
    AgentNotify {
        action: String,
        notification: Option<String>,
    },
    PickerCandidates {
        mode: String,
    },
    PickerTarget {
        selection: String,
    },
    PickerCommand {
        command_id: String,
    },
    PickerPreview(PreviewArgs),
    PickerRun {
        mode: String,
        preview_program: String,
    },
    HelperFocusUnderlying,
    HelperClose {
        session: String,
        pane_id: String,
    },
    PluginSwitch(SwitchArgs),
    SidecarPlan(SwitchArgs),
    SidecarPrepare(SwitchArgs),
    SidecarWaitAttached {
        session: String,
        previous_count: u32,
    },
    SidecarRun(SwitchArgs),
}

struct SwitchArgs {
    session: String,
    kind: String,
    tab_id: String,
    pane_id: String,
}

impl CliCommand {
    fn parse(raw_args: Vec<String>) -> Result<Self, String> {
        let mut args = raw_args.into_iter();
        let argv0 = args.next().unwrap_or_default();
        let binary = Path::new(&argv0).file_name().and_then(|name| name.to_str());
        match binary {
            Some("zellij-pane-picker") => return Ok(Self::picker_alias(argv0, args)),
            Some("zellij-context-toggle") => return Ok(Self::ContextToggleRun),
            Some("zellij-nav-diagnose-context") => return Ok(Self::Diagnose),
            Some("zellij-nav-plugin-switch") => {
                return Ok(Self::PluginSwitch(SwitchArgs::from_args(args)))
            }
            Some("zellij-nav-sidecar") => return Ok(Self::SidecarRun(SwitchArgs::from_args(args))),
            _ => {}
        }

        let command = args.next();

        match command.as_deref() {
            Some("toggle") => Ok(Self::Toggle),
            Some("context-toggle-run") => Ok(Self::ContextToggleRun),
            Some("diagnose") => Ok(Self::Diagnose),
            Some("agent-notify") => Ok(Self::AgentNotify {
                action: args.next().unwrap_or_default(),
                notification: args.next(),
            }),
            Some("picker-candidates") => Ok(Self::PickerCandidates {
                mode: args.next().unwrap_or_else(|| "--all".to_string()),
            }),
            Some("picker-target") => Ok(Self::PickerTarget {
                selection: args.next().unwrap_or_default(),
            }),
            Some("picker-command") => Ok(Self::PickerCommand {
                command_id: args.next().unwrap_or_default(),
            }),
            Some("picker-preview") => Ok(Self::PickerPreview(preview_args(args))),
            Some("picker-run") => Ok(Self::PickerRun {
                mode: args.next().unwrap_or_else(|| "--all".to_string()),
                preview_program: args
                    .next()
                    .unwrap_or_else(|| "zellij-pane-picker".to_string()),
            }),
            Some("helper-focus-underlying") => Ok(Self::HelperFocusUnderlying),
            Some("helper-close") => Ok(Self::HelperClose {
                session: args.next().unwrap_or_default(),
                pane_id: args.next().unwrap_or_default(),
            }),
            Some("plugin-switch") => Ok(Self::PluginSwitch(SwitchArgs::from_args(args))),
            Some("sidecar-plan") => Ok(Self::SidecarPlan(SwitchArgs::from_args(args))),
            Some("sidecar-prepare") => Ok(Self::SidecarPrepare(SwitchArgs::from_args(args))),
            Some("sidecar-wait-attached") => {
                let session = args.next().unwrap_or_default();
                let previous_count = args
                    .next()
                    .unwrap_or_default()
                    .parse::<u32>()
                    .map_err(|_| "invalid previous client count".to_string())?;
                Ok(Self::SidecarWaitAttached {
                    session,
                    previous_count,
                })
            }
            Some("sidecar-run") => Ok(Self::SidecarRun(SwitchArgs::from_args(args))),
            Some("navigate") => Ok(Self::Navigate {
                target_json: args.next().unwrap_or_default(),
            }),
            Some("record-current") => Ok(Self::RecordCurrent {
                reason: args.next().unwrap_or_else(|| "external".to_string()),
            }),
            Some("repo") => Ok(match args.next() {
                Some(repo) => Self::RepoTo { repo },
                None => Self::Repo,
            }),
            Some("repo-to") => Ok(Self::RepoTo {
                repo: args.next().unwrap_or_default(),
            }),
            Some("projects") if args.next().as_deref() == Some("--json") => Ok(Self::ProjectsJson),
            Some("auto-project") => Ok(Self::AutoProject),
            Some("reload-projects") => Ok(Self::ReloadProjects),
            _ => Err(usage()),
        }
    }

    fn picker_alias(argv0: String, mut args: impl Iterator<Item = String>) -> Self {
        let mode = args.next().unwrap_or_else(|| "--all".to_string());
        match mode.as_str() {
            "--render-preview" => Self::PickerPreview(preview_args(args)),
            "--session-manager" => Self::PickerCommand {
                command_id: "session-manager".to_string(),
            },
            _ => Self::PickerRun {
                mode,
                preview_program: argv0,
            },
        }
    }

    fn execute(self) -> Result<u8, String> {
        let runtime = Runtime::from_env();

        match self {
            Self::Toggle => navigation::toggle(&runtime),
            Self::ContextToggleRun => Ok(helper::toggle_context(&runtime)),
            Self::Navigate { target_json } => Ok(navigation::navigate(&runtime, &target_json)),
            Self::RecordCurrent { reason } => {
                navigation::record_current(&runtime, &reason);
                Ok(0)
            }
            Self::Repo => project::run(&runtime),
            Self::RepoTo { repo } => project::run_to(&runtime, &repo),
            Self::ProjectsJson => print_output(project::projects_json(&runtime)),
            Self::AutoProject => project::auto_project(&runtime),
            Self::ReloadProjects => project::reload_projects(&runtime),
            Self::Diagnose => print_output(diagnose::run(&runtime)),
            Self::AgentNotify {
                action,
                notification,
            } => runtime.agent_notify(&action, notification.as_deref()),
            Self::PickerCandidates { mode } => print_output(picker::candidates(&runtime, &mode)),
            Self::PickerTarget { selection } => {
                let output = picker::target_from_selection(&selection)?;
                println!("{output}");
                Ok(0)
            }
            Self::PickerCommand { command_id } => picker::run_command(&runtime, &command_id),
            Self::PickerPreview(args) => print_output(Ok(picker::preview(&runtime, &args))),
            Self::PickerRun {
                mode,
                preview_program,
            } => picker::run(&runtime, &mode, &preview_program),
            Self::HelperFocusUnderlying => helper::focus_underlying(&runtime),
            Self::HelperClose { session, pane_id } => helper::close(&runtime, &session, &pane_id),
            Self::PluginSwitch(args) => plugin_switch(&runtime, args),
            Self::SidecarPlan(args) => sidecar_plan(args),
            Self::SidecarPrepare(args) => sidecar_prepare(&runtime, args),
            Self::SidecarWaitAttached {
                session,
                previous_count,
            } => {
                let exit = sidecar::wait_attached(
                    &runtime,
                    &session,
                    previous_count,
                    sidecar::WaitPolicy::from_env(),
                )?;
                print_exit(exit)
            }
            Self::SidecarRun(args) => sidecar_launch(&runtime, args),
        }
    }
}

impl SwitchArgs {
    fn from_args(mut args: impl Iterator<Item = String>) -> Self {
        Self {
            session: args.next().unwrap_or_default(),
            kind: args.next().unwrap_or_else(|| "session".to_string()),
            tab_id: args.next().unwrap_or_default(),
            pane_id: args.next().unwrap_or_default(),
        }
    }
}

fn preview_args(mut args: impl Iterator<Item = String>) -> PreviewArgs {
    PreviewArgs {
        kind: args.next().unwrap_or_default(),
        session: args.next().unwrap_or_default(),
        tab_id: args.next().unwrap_or_default(),
        pane_id: args.next().unwrap_or_default(),
        command_id: args.next().unwrap_or_default(),
        label: args.next().unwrap_or_default(),
    }
}

fn plugin_switch(runtime: &Runtime, args: SwitchArgs) -> Result<u8, String> {
    let target = args.plugin_target();
    let exit = match target {
        Ok(target) => plugin_switch::run(runtime, target),
        Err(exit) => exit,
    };
    print_exit(exit)
}

fn sidecar_plan(args: SwitchArgs) -> Result<u8, String> {
    let target = args.sidecar_target();
    let exit = match target {
        Ok(target) => sidecar::plan(target),
        Err(exit) => exit,
    };
    print_exit(exit)
}

fn sidecar_prepare(runtime: &Runtime, args: SwitchArgs) -> Result<u8, String> {
    let target = args.sidecar_target();
    let exit = match target {
        Ok(target) => sidecar::prepare(runtime, &target),
        Err(exit) => Ok(exit),
    }?;
    print_exit(exit)
}

fn sidecar_launch(runtime: &Runtime, args: SwitchArgs) -> Result<u8, String> {
    let target = args.sidecar_target();
    let exit = match target {
        Ok(target) => sidecar::launch(
            runtime,
            target,
            sidecar::WaitPolicy::from_env(),
            sidecar::StatusPolicy::from_env(),
        ),
        Err(exit) => Err(exit),
    };
    match exit {
        Ok(exit) | Err(exit) => print_exit(exit),
    }
}

impl SwitchArgs {
    fn plugin_target(self) -> Result<plugin_switch::SwitchTarget, CommandOutput> {
        plugin_switch::target_from_args(self.session, self.kind, self.tab_id, self.pane_id)
    }

    fn sidecar_target(self) -> Result<sidecar::SidecarTarget, CommandOutput> {
        sidecar::target_from_args(self.session, self.kind, self.tab_id, self.pane_id)
    }
}

fn print_output(result: Result<String, String>) -> Result<u8, String> {
    let output = result?;
    print!("{output}");
    Ok(0)
}

fn print_exit(exit: CommandOutput) -> Result<u8, String> {
    print!("{}", exit.stdout);
    eprint!("{}", exit.stderr);
    Ok(exit.code)
}

fn exit(result: Result<u8, String>) -> ExitCode {
    match result {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("zellij-nav: {err}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> String {
    "usage: zellij-nav <toggle|context-toggle-run|navigate TARGET_JSON|record-current REASON|repo [REPO]|repo-to REPO|projects --json|auto-project|reload-projects|diagnose|agent-notify ACTION|picker-candidates MODE|picker-target SELECTION|picker-command COMMAND_ID|picker-preview KIND SESSION TAB_ID PANE_ID COMMAND_ID LABEL|picker-run MODE PREVIEW_PROGRAM|helper-focus-underlying|helper-close SESSION PANE_ID|plugin-switch SESSION KIND TAB_ID PANE_ID|sidecar-plan SESSION KIND TAB_ID PANE_ID|sidecar-prepare SESSION KIND TAB_ID PANE_ID|sidecar-wait-attached SESSION PREVIOUS_CLIENT_COUNT|sidecar-run SESSION KIND TAB_ID PANE_ID>".to_string()
}
