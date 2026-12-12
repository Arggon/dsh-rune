//! Embedded browser tabs and navigation.

use rune::{TextEdit, Tx};

use super::types::*;

use super::App;

impl App {
    /// Open the embedded browser, creating its host on first use.
    pub fn open_browser(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        self.view = View::Browser;
        if self.browser_tab.is_none() {
            self.new_browser_tab(tx);
        }
        tx.instant();
    }

    pub(super) fn ensure_browser(&mut self) {
        if self.browser.is_some() {
            return;
        }
        let mut host = browser_pane::BrowserHost::new();
        if let Some(wake) = &self.wake {
            host.set_waker(wake.clone());
        }
        host.fetch_in_background();
        self.browser = Some(host);
    }

    /// Open a URL in the embedded browser.
    pub fn open_browser_url(&mut self, url: &str, tx: &mut Tx) {
        self.open_browser_at(url);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the browser without touching focus or the frame clock.
    pub fn open_browser_at(&mut self, url: &str) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        let tab = match self.browser_tab.filter(|id| host.tab(*id).is_some()) {
            Some(tab) => {
                host.navigate(tab, url);
                tab
            }
            None => {
                let tab = host.open_tab(url);
                self.browser_tab = Some(tab);
                tab
            }
        };
        host.set_visible_tabs(&[tab]);
        self.browser_url = TextEdit::new(url);
        self.view = View::Browser;
    }

    /// Open a local file in a fresh browser tab rooted at `roots`.
    pub fn open_browser_file(&mut self, path: &std::path::Path, roots: Vec<String>) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        let url = crate::workspace_files::file_url(path);
        let tab = host.open_tab_with_roots(&url, roots, false);
        self.browser_tab = Some(tab);
        self.browser_url = TextEdit::new(url);
        self.view = View::Browser;
        host.set_visible_tabs(&[tab]);
    }

    /// Open a fresh browser tab.
    pub fn new_browser_tab(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        let tab = host.open_tab("about:blank");
        self.browser_tab = Some(tab);
        self.browser_url = TextEdit::new("");
        self.view = View::Browser;
        host.set_visible_tabs(&[tab]);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the active tab from the address field.
    pub fn navigate_browser(&mut self, tx: &mut Tx) {
        let url = self.browser_url.text.trim().to_string();
        if url.is_empty() {
            return;
        }
        self.open_browser_url(&url, tx);
    }

    /// Select one browser tab.
    pub fn select_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        if let Some(host) = self.browser.as_mut()
            && let Some(tab) = host.tab(id)
        {
            self.browser_url = TextEdit::new(tab.url.clone());
            self.browser_tab = Some(id);
            host.set_visible_tabs(&[id]);
            tx.instant();
        }
    }

    /// Close one browser tab.
    pub fn close_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        host.close_tab(id);
        let next = host.tabs().last().map(|tab| tab.id);
        self.browser_tab = next;
        if let Some(tab) = next.and_then(|id| host.tab(id)) {
            self.browser_url = TextEdit::new(tab.url.clone());
        }
        tx.instant();
    }
}
