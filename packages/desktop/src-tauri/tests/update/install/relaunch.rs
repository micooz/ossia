use super::*;

#[test]
fn relaunch_shell_leads_its_own_process_group() {
    let child = shell("exec /bin/ps -o pgid= -p $$")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        pid.to_string()
    );
}
