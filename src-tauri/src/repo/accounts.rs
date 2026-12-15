use super::{command, Result};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use std::{io::Write, process::Stdio, time::Duration};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Account {
    pub server: String,
    pub login: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectLink {
    pub full_name: String,
    pub clone_url: String,
    #[serde(default)]
    pub private: bool,
}
#[derive(Serialize)]
pub struct Page {
    pub account: Account,
    pub repos: Vec<ProjectLink>,
    pub more: bool,
}

pub(crate) fn server(url: &str) -> Result<Url> {
    let address = Url::parse(url).map_err(|_| "Enter the full HTTPS server address.")?;
    if address.scheme() != "https"
        || address.host_str().is_none()
        || !address.username().is_empty()
        || address.password().is_some()
        || address.query().is_some()
        || address.fragment().is_some()
        || address.path() != "/"
        || url.chars().any(char::is_control)
    {
        return Err(
            "Use an HTTPS server address without credentials, paths or query strings.".into(),
        );
    }
    Ok(address)
}

// Use GCM's native prompts. Neither tokens nor API responses containing extra account data
// cross the IPC boundary. Work outside any project so local Git config cannot select a helper.
fn credential(host: &str, login: &str, save: Option<&str>) -> Result<String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut cmd = command(dir.path());
    cmd.env("GIT_CEILING_DIRECTORIES", dir.path())
        .env("GCM_GUI_PROMPT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if host != "github.com" {
        cmd.args(["-c", "credential.provider=generic"]);
    }
    let mut child = cmd
        .args([
            "credential-manager",
            if save.is_some() { "store" } else { "get" },
        ])
        .spawn()
        .map_err(|_| "Install Git for Windows with Git Credential Manager.")?;
    let mut request = format!("protocol=https\nhost={host}\n");
    if !login.is_empty() {
        request.push_str(&format!("username={login}\n"))
    }
    if let Some(secret) = save {
        request.push_str(&format!("password={secret}\n"))
    }
    request.push('\n');
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.as_bytes())
        .map_err(|_| "Credential prompt closed.")?;
    let output = child
        .wait_with_output()
        .map_err(|_| "Git Credential Manager did not respond.")?;
    if !output.status.success() {
        return Err("Could not sign in. Check Git Credential Manager and your account.".into());
    }
    if save.is_some() {
        return Ok(String::new());
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("password="))
        .filter(|v| !v.is_empty())
        .map(String::from)
        .ok_or("Sign-in canceled or no credential found.".into())
}
fn validate_login(login: &str) -> Result<()> {
    if login.len() > 128
        || !login
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'))
    {
        return Err("Enter your account name.".into());
    }
    Ok(())
}
#[cfg(windows)]
fn prompt_token(host: &str, login: &str) -> Result<String> {
    use windows_sys::Win32::Security::Credentials::*;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let message=wide(&format!("Enter the Gitea access token for {login} on {host} in the password field. KalaSetu will save it to Git Credential Manager only after verification."));
    let caption = wide("KalaSetu by TPlusPlus · Connect Gitea");
    let target = wide(host);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszCaptionText: caption.as_ptr(),
        pszMessageText: message.as_ptr(),
        ..Default::default()
    };
    let mut username = wide(login);
    username.resize(514, 0);
    let mut password = [0u16; 256];
    let mut save = 0;
    // All UTF-16 buffers remain alive for the call and the lengths include the terminators.
    let result = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            std::ptr::null(),
            0,
            username.as_mut_ptr(),
            username.len() as u32,
            password.as_mut_ptr(),
            password.len() as u32,
            &mut save,
            CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    let end = password.iter().position(|&c| c == 0).unwrap_or_default();
    let token = String::from_utf16(&password[..end]).unwrap_or_default();
    password.fill(0);
    if result != 0 || token.trim().is_empty() || token.chars().any(char::is_control) {
        return Err("Sign-in canceled or no valid token provided.".into());
    }
    Ok(token)
}
#[cfg(not(windows))]
fn prompt_token(_: &str, _: &str) -> Result<String> {
    Err("Use Git Credential Manager on this platform.".into())
}

pub fn browse(account: Account, page: u32, reconnect: bool) -> Result<Page> {
    page_for(account, page, true, reconnect)
}
fn page_for(account: Account, page: u32, persist: bool, reconnect: bool) -> Result<Page> {
    let base = server(&account.server)?;
    let host = base.origin().ascii_serialization();
    let domain = host.strip_prefix("https://").ok_or("Invalid address")?;
    let github = domain == "github.com";
    if !github && account.login.is_empty() {
        return Err("Enter your Gitea username.".into());
    }
    validate_login(&account.login)?;
    if reconnect && github {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut login = command(temp.path());
        login.args([
            "credential-manager",
            "github",
            "login",
            "--browser",
            "--force",
        ]);
        if !account.login.is_empty() {
            login.args(["--username", &account.login]);
        }
        if !login.output().is_ok_and(|o| o.status.success()) {
            return Err("GitHub sign-in did not finish.".into());
        }
    }
    let token = if reconnect && !github {
        prompt_token(domain, &account.login)?
    } else {
        credential(domain, &account.login, None)?
    };
    let api = if github {
        "https://api.github.com".into()
    } else {
        format!("{host}/api/v1")
    };
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(25))
        .user_agent("KalaSetu/0.4")
        .build()
        .map_err(|_| "HTTPS is unavailable.")?;
    let get = |path: &str, basic: bool| -> Result<reqwest::blocking::Response> {
        let request = client.get(format!("{api}/{path}"));
        let request = if basic {
            request.basic_auth(&account.login, Some(&token))
        } else {
            request.header(
                "Authorization",
                format!(
                    "{} {token}",
                    if github || (token.starts_with("eyJ") && token.matches('.').count() == 2) {
                        "Bearer"
                    } else {
                        "token"
                    }
                ),
            )
        };
        request.send().map_err(|_| {
            "Cannot reach this Git server. Check your connection and HTTPS address.".to_string()
        })
    };
    #[derive(Deserialize)]
    struct User {
        login: String,
    }
    let first = get("user", false)?;
    let basic = !github && !reconnect && first.status() == reqwest::StatusCode::UNAUTHORIZED;
    let response = if basic { get("user", true)? } else { first };
    if !response.status().is_success() {
        return Err(format!(
            "Server returned {}. Check your sign-in and profile access in Git Credential Manager.",
            response.status()
        ));
    }
    let user: User = response
        .json()
        .map_err(|_| "Could not verify this account.")?;
    validate_login(&user.login)?;
    if !account.login.is_empty() && !user.login.eq_ignore_ascii_case(&account.login) {
        return Err("The signed-in account does not match the selected name.".into());
    }
    let size = 30;
    let params = if github {
        format!("per_page={size}&sort=updated")
    } else {
        format!("limit={size}")
    };
    let response = get(&format!("user/repos?page={}&{params}", page.max(1)), basic)?;
    if !response.status().is_success() {
        return Err(format!(
            "Server returned {}. Check repository access.",
            response.status()
        ));
    }
    let mut repos: Vec<ProjectLink> = response
        .json()
        .map_err(|_| "Could not read the project list.")?;
    let more = repos.len() >= size;
    repos.retain(|r| {
        Url::parse(&r.clone_url).is_ok_and(|u| {
            u.origin() == base.origin()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
    });
    if !github && page == 1 && persist {
        credential(domain, &user.login, Some(&token))?;
    }
    Ok(Page {
        account: Account {
            server: host,
            login: user.login,
        },
        repos,
        more,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses a saved Gitea test sign-in. Set KALASETU_GITEA_URL and KALASETU_GITEA_LOGIN."]
    fn gitea_listing() {
        let account = Account {
            server: std::env::var("KALASETU_GITEA_URL").unwrap(),
            login: std::env::var("KALASETU_GITEA_LOGIN").unwrap(),
        };
        let page = page_for(account, 1, false, false).unwrap();
        assert!(page
            .repos
            .iter()
            .all(|p| p.clone_url.starts_with(&page.account.server)));
    }
    #[test]
    fn addresses() {
        assert!(server("https://studio.example:3000").is_ok());
        for url in [
            "http://studio.example",
            "https://user:pass@host",
            "https://host/api",
            "https://host/?token=x",
        ] {
            assert!(server(url).is_err());
        }
        assert!(validate_login("user\nhost=other").is_err())
    }
    #[test]
    #[ignore = "Uses an existing GitHub sign-in to read one page without logging repository names"]
    fn authenticated_listing() {
        let result = browse(
            Account {
                server: "https://github.com".into(),
                login: std::env::var("KALASETU_TEST_LOGIN").unwrap(),
            },
            1,
            false,
        )
        .unwrap();
        assert!(!result.repos.is_empty());
        assert!(result
            .repos
            .iter()
            .all(|r| r.clone_url.starts_with("https://github.com/")));
    }
}
pub fn clone_identity(account: &Account, url: &str) -> Result<String> {
    validate_login(&account.login)?;
    let origin = server(&account.server)?.origin();
    let target = Url::parse(url).map_err(|_| "Invalid project address.")?;
    if target.origin() != origin
        || account.login.is_empty()
        || !target.username().is_empty()
        || target.password().is_some()
    {
        return Err("Choose a project from the connected server.".into());
    }
    Ok(format!(
        "credential.{}.username={}",
        origin.ascii_serialization(),
        account.login
    ))
}
#[test]
fn clone_identity_is_scoped_to_the_selected_host() {
    let a = Account {
        login: "artist".into(),
        server: "https://studio.example".into(),
    };
    assert_eq!(
        clone_identity(&a, "https://studio.example/art/film.git").unwrap(),
        "credential.https://studio.example.username=artist"
    );
    assert!(clone_identity(&a, "https://other.example/art/film.git").is_err());
    assert!(clone_identity(&a, "https://studio.example:3443/art/film.git").is_err());
}
