use super::*;

pub fn read_connectors(repo_root: &Path, profile: &str) -> Result<Vec<Connector>, String> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| repo_root.to_path_buf());
    let aux = crate::runtime::launch_bundle::resolve_aux_root(
        repo_root,
        &cwd,
        &crate::runtime::launch::ProcessEnvironment,
    )
    .map_err(|error| error.to_string())?;
    let mut dump_command = Command::new("node");
    dump_command
        .args(aux.profile_args(profile, &["--dump-config"]))
        .current_dir(&aux.root);
    aux.apply_env(&mut dump_command);
    let output = dump_command
        .output()
        .map_err(|error| format!("cannot run node: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let detail = tail(detail, MAX_DIAGNOSTIC_CHARS);
        let code = output
            .status
            .code()
            .map_or_else(|| "signal".to_owned(), |code| code.to_string());
        return Err(if detail.trim().is_empty() {
            format!("config dump failed (exit code {code})")
        } else {
            format!("{} (exit code {code})", detail.trim())
        });
    }
    if output.stdout.len() > MAX_DUMP_BYTES {
        return Err(format!(
            "config dump is too large: {} bytes",
            output.stdout.len()
        ));
    }
    Ok(parse_connectors_dump(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

pub fn parse_connectors_dump(dump: &str) -> Vec<Connector> {
    if dump.len() > MAX_DUMP_BYTES {
        return Vec::new();
    }
    let mut connectors = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for entry in dump_entries(dump) {
        let Some(connector) = connector_from(&entry) else {
            continue;
        };
        if seen.insert(connector.server.clone()) {
            connectors.push(connector);
        }
    }
    connectors
}

pub fn profile_files(home: &Path, profile: &str) -> ProfileFiles {
    let dir = home.join("profiles").join(profile);
    let patch = existing_file(dir.join("cordis.patch.yml"));
    let config = existing_file(dir.join("cordis.yml"));
    let package = existing_file(dir.join("package.json"));
    ProfileFiles {
        dir,
        patch,
        config,
        package,
    }
}
