//! The scopes the family asks are the ones syncd's Drive calls need: the token a
//! sign-in gets (for exactly the scopes the authorize request named) is accepted by every call
//! the Drive replica makes, and a token without the scope of a service is refused by the fake as
//! Google refuses it.

use super::rig::*;
use account_core::AccountId;
use account_core::{Credential, SecretText};
use account_provider::{Presented, Provider, ProviderSession, SignIn, SignInStep};
use account_sheet::SignInInput;
use base_time::UnixSeconds;
use http_core::Http;
use http_core::http::Method;

fn account() -> AccountId {
    AccountId::parse("22222222-2222-4222-8222-222222222222").expect("account id")
}

/// The scopes the sign-in asked of the fake issuer.
async fn asked(rig: &Rig) -> String {
    let mut signin = rig.provider.sign_in(start()).expect("sign in");
    let SignInStep::OpenBrowser { url } = signin.next(SignInInput::Start).await else {
        panic!("expected the browser")
    };
    let page = url.as_str().to_owned();
    let browser = tokio::spawn(async move { browse(&page).await });
    until_settled(&mut signin, 200).await;
    browser.await.expect("task").expect("browser");
    rig.google
        .issuer
        .authorize_queries()
        .pop()
        .and_then(|q| q.into_iter().find(|(n, _)| n == "scope").map(|(_, v)| v))
        .expect("a scope in the authorize request")
}

async fn bearer_for(rig: &Rig, scope: &str, audience_slug: &str) -> String {
    let refresh = rig.google.issuer.seed_refresh(CLIENT_ID, scope);
    let session = rig
        .provider
        .open(
            &account(),
            Presented::Credential(Credential::OAuth {
                access: SecretText::new("stale"),
                refresh: SecretText::new(refresh),
                expires_at: UnixSeconds(0),
                granted: account_core::GrantedScopes::default(),
            }),
        )
        .await
        .expect("open");
    let token = session
        .access_token(&audience(audience_slug))
        .await
        .expect("a token");
    token.value.expose().to_owned()
}

/// One request of the Drive replica.
struct Call {
    name: &'static str,
    method: Method,
    path: &'static str,
    body: &'static str,
}

async fn call(
    rig: &Rig,
    method: Method,
    path: &str,
    token: &str,
    body: &str,
    extra: &[(&str, &str)],
) -> u16 {
    let url = format!("{}{path}", rig.google.api.base_url());
    let url = base_url::WebUrl::parse(&url).expect("url");
    let mut request =
        http_core::request(method, &url).header("Authorization", format!("Bearer {token}"));
    for (name, value) in extra {
        request = request.header(*name, *value);
    }
    let request = request.body(body.as_bytes().to_vec()).expect("request");
    Wire::default()
        .send(request)
        .await
        .expect("answer")
        .status()
        .as_u16()
}

#[tokio::test]
async fn the_scopes_asked_cover_every_drive_call_the_replica_makes() {
    let rig = Rig::new(PLAIN).await;
    let scope = asked(&rig).await;
    assert!(scope.contains("auth/drive.appdata"), "{scope}");
    let token = bearer_for(&rig, &scope, "google_drive").await;
    let json = [("Content-Type", "application/json")];
    let root = r#"{"name":"Notes","mimeType":"application/vnd.google-apps.folder","parents":["appDataFolder"]}"#;
    let call_of =
        |name: &'static str, method: Method, path: &'static str, body: &'static str| Call {
            name,
            method,
            path,
            body,
        };
    let calls = [
        call_of(
            "about",
            Method::GET,
            "/drive/v3/about?fields=storageQuota",
            "",
        ),
        call_of(
            "start token",
            Method::GET,
            "/drive/v3/changes/startPageToken",
            "",
        ),
        call_of(
            "app root",
            Method::GET,
            "/drive/v3/files/appDataFolder?fields=id",
            "",
        ),
        call_of(
            "listing",
            Method::GET,
            "/drive/v3/files?spaces=appDataFolder&q=trashed%20%3D%20false",
            "",
        ),
        call_of("make a folder", Method::POST, "/drive/v3/files", root),
        call_of(
            "changes",
            Method::GET,
            "/drive/v3/changes?pageToken=0&spaces=appDataFolder",
            "",
        ),
        call_of(
            "resumable start",
            Method::POST,
            "/upload/drive/v3/files?uploadType=resumable",
            r#"{"name":"a","parents":["appDataFolder"]}"#,
        ),
    ];
    for c in calls {
        let status = call(&rig, c.method, c.path, &token, c.body, &json).await;
        assert!(
            status < 300 || status == 308,
            "{}: Drive refused the scopes asked ({status}): {scope}",
            c.name
        );
    }
    // A token without the Drive scope is refused, as Google refuses it.
    let calendar_only = bearer_for(
        &rig,
        "openid https://www.googleapis.com/auth/calendar",
        "google_calendar",
    )
    .await;
    assert_eq!(
        call(
            &rig,
            Method::GET,
            "/drive/v3/about?fields=storageQuota",
            &calendar_only,
            "",
            &[]
        )
        .await,
        403
    );
}
