fn command_uses_project_config(command: &Command) -> bool {
    matches!(
        command,
        Command::Check { .. }
            | Command::CheckTree { .. }
            | Command::CheckLines { .. }
            | Command::CheckJsonl(..)
            | Command::FixTree { .. }
            | Command::Fix { .. }
            | Command::Debug { .. }
            | Command::TestExamples { .. }
            | Command::Plan { .. }
            | Command::ListRules { .. }
            | Command::Doctor { .. }
            | Command::ConfigStatus { .. }
    )
}
