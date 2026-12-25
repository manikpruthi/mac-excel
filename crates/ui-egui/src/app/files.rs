use super::{Json, Notice, NoticeKind, OpenWindow, SheetApp, clean_error, json};

impl SheetApp {
    pub fn open_path(&mut self, path: &str) {
        match self.run("file.open", json!({"path": path})) {
            Ok(r) => self.after_open(Some(path), &r),
            // A password-protected workbook: ask for the password; the dialog opens it.
            Err(e) if e.contains(gridcraft_engine::io::PASSWORD_REQUIRED) => self.open_dialog("openPassword", json!({"path": path})),
            Err(e) if e.contains(gridcraft_engine::io::MODIFY_PASSWORD_REQUIRED) => {
                self.open_dialog("openPassword", json!({"path": path, "modify": true}))
            }
            Err(e) => self.message = Some(("Mac Excel".into(), clean_error(&e))),
        }
        self.after_engine();
    }

    /// What follows a successful `file.open`: the workbook shows (not the Backstage), the Recent
    /// list (for a file on disk) and the open warnings notice. Shared by File › Open, the
    /// password dialog and the control channel.
    pub fn after_open(&mut self, path: Option<&str>, r: &Json) {
        self.backstage = None;
        if let Some(path) = path {
            self.ui.recent.retain(|p| p != path);
            self.ui.recent.insert(0, path.to_string());
            self.ui.recent.truncate(20);
        }
        self.show_open_warnings(r);
    }

    /// Turns the `warnings` a `file.open` result carries into an info-bar notice, choosing the
    /// most important one. The Sheets fallback advisory stays visible alongside other warnings.
    pub fn show_open_warnings(&mut self, r: &Json) {
        use gridcraft_engine::io::GOOGLE_SHEETS_ADVISORY_PREFIX as SHEETS_ADVISORY_PREFIX;
        // The opened workbook's window shows them, however it was opened (a script may have run
        // `file.open` on the session directly).
        self.follow_active_window();
        let Some(list) = r.get("warnings").and_then(Json::as_array) else {
            self.notice = None;
            return;
        };
        let msgs: Vec<&str> = list.iter().filter_map(Json::as_str).collect();
        if msgs.is_empty() {
            // A clean open clears any notice left over from the previous document.
            self.notice = None;
            return;
        }
        let sheets = msgs.iter().copied().find(|m| m.starts_with(SHEETS_ADVISORY_PREFIX));
        let vba: Vec<&str> = msgs
            .iter()
            .copied()
            .filter(|m| {
                // The Sheets advisory can include a worksheet or function name containing these words.
                !m.starts_with(SHEETS_ADVISORY_PREFIX) && (m.to_lowercase().contains("macro") || m.contains("VBA"))
            })
            .collect();
        if !vba.is_empty() {
            // The reader says "dropped" when the VBA project was missing or unreadable; never promise to keep it then.
            let dropped = vba.iter().any(|m| m.contains("dropped"));
            let text = if dropped {
                "This workbook's VBA macros could not be loaded and were dropped, so they will not be in the saved file. Keep the original file."
            } else {
                "This workbook contains VBA macros. Mac Excel keeps them when you save as .xlsm, but does not run them."
            };
            let mut text = text.to_owned();
            if let Some(sheets) = sheets {
                text.push('\n');
                text.push_str(sheets);
            }
            self.notice = Some(Notice { text, kind: NoticeKind::Warning, action: Some(("What this means".into(), "macros".into())) });
        } else {
            let mut text = if msgs.len() == 1 {
                msgs[0].to_string()
            } else {
                format!("{} items in this file were handled differently. First: {}", msgs.len(), msgs[0])
            };
            if let Some(sheets) = sheets.filter(|warning| *warning != msgs[0]) {
                text.push('\n');
                text.push_str(sheets);
            }
            self.notice = Some(Notice { text, kind: NoticeKind::Info, action: None });
        }
    }

    /// The open windows in order, for the Switch Windows lists.
    pub fn open_windows(&self) -> Vec<OpenWindow> {
        let active = self.session.active_window();
        self.session
            .windows()
            .iter()
            .filter_map(|w| {
                let d = self.session.documents().iter().find(|d| d.uid == w.doc_uid)?;
                let title = self.session.window_title(w.id)?;
                Some(OpenWindow { window: w.id, doc: d.uid, title, dirty: d.is_dirty(), active: active == Some(w.id) })
            })
            .collect()
    }

    /// Opens files that arrived asynchronously (web file picker, dropped files).
    pub(super) fn poll_async_opens(&mut self) {
        let arrived: Vec<(String, Vec<u8>)> = self
            .services
            .inbox
            .as_ref()
            .map(|i| std::mem::take(&mut *i.lock().unwrap_or_else(std::sync::PoisonError::into_inner)))
            .unwrap_or_default();
        for (name, bytes) in arrived {
            let b64 = gridcraft_engine::io::base64_encode(&bytes);
            match self.run("file.open", json!({"name": &name, "base64": &b64})) {
                // A file picked from File › Open (web) arrives here: show it, not the Backstage.
                Ok(r) => {
                    self.backstage = None;
                    self.show_open_warnings(&r);
                }
                Err(e) if e.contains(gridcraft_engine::io::PASSWORD_REQUIRED) => {
                    self.backstage = None;
                    self.open_dialog("openPassword", json!({"name": name, "base64": b64}));
                }
                Err(e) if e.contains(gridcraft_engine::io::MODIFY_PASSWORD_REQUIRED) => {
                    self.backstage = None;
                    self.open_dialog("openPassword", json!({"name": name, "base64": b64, "modify": true}));
                }
                Err(e) => self.message = Some(("Mac Excel".into(), clean_error(&e))),
            }
            self.after_engine();
        }
    }

    /// AutoSave: save workbooks that have a file shortly after they change. This decision lives in
    /// `logic` so a hidden or logic-only frame still saves; the monotonic timestamp check keeps a
    /// forced hidden UI pass from saving the same change twice.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        let dirty_xlsx = self.session.active().is_some_and(|d| {
            d.is_dirty()
                && d.path.as_deref().is_some_and(|p| gridcraft_engine::io::FileKind::from_path(p) == Some(gridcraft_engine::io::FileKind::Xlsx))
        });
        let now = crate::monotonic_ms();
        let uid = self.session.active().map_or(0, |d| d.uid);
        self.autosave_failures.retain(|id, _| self.session.documents().iter().any(|d| d.uid == *id && d.is_dirty()));
        let failure = self.autosave_failures.get(&uid);
        if let Some(failure) = failure {
            let Some(retry_at) = failure.retry_at else { return };
            if now < retry_at {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64((retry_at - now) / 1000.0));
                return;
            }
        }
        let attempts = failure.map_or(0, |f| f.attempts);
        let autosave_due =
            self.ui.autosave && self.editor.is_none() && self.text_box_editor.is_none() && now - self.grid.last_autosave > 2000.0 && dirty_xlsx;
        if autosave_due {
            self.grid.last_autosave = now;
            self.store_view_state();
            match self.session.execute("file.save", json!({})) {
                Ok(_) => {
                    self.autosave_failures.remove(&uid);
                }
                Err(e) => {
                    let retry = matches!(e, gridcraft_engine::EngineError::TemporarySave(_));
                    let attempts = attempts.saturating_add(1);
                    let delay = 2000.0 * f64::from(1u32 << attempts.min(5));
                    self.autosave_failures.insert(
                        uid,
                        crate::AutoSaveFailure {
                            attempts,
                            retry_at: retry.then_some(now + delay),
                            message: format!("AutoSave failed. Your edits are still open. {e}"),
                        },
                    );
                    crate::macro_ui::ask(self, "AutoSave", "file.save", &json!({}), &e.to_string());
                    if retry {
                        ctx.request_repaint_after(std::time::Duration::from_secs(2));
                    }
                }
            }
        } else if self.ui.autosave && dirty_xlsx {
            // Keep checking even when no input arrives while the window is hidden.
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
    }

    /// Flip AutoSave (title-bar switch / Options ▸ Save). Persisted with the other UI
    /// preferences, so it stays as the user left it across restarts (#1901).
    pub fn toggle_autosave(&mut self) {
        self.ui.autosave = !self.ui.autosave;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_sheets_warning_uses_the_regular_file_open_notice() {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        let warning: &str = &format!(
            "{}could not be restored and may keep returning saved fallback values when inputs change. Affected cells (1 total): 'VBA macros'!A1.",
            gridcraft_engine::io::GOOGLE_SHEETS_ADVISORY_PREFIX
        );
        app.show_open_warnings(&json!({"warnings": [warning]}));
        let notice = app.notice.as_ref().unwrap();
        assert_eq!(notice.text, warning);
        assert_eq!(notice.kind, NoticeKind::Info);
        assert!(notice.action.is_none());

        let kept = "macros (VBA project) were kept but not executed";
        let dropped = "macros (VBA project) reference a missing part and were dropped";
        let other = "links to external workbooks are not supported";
        for (warnings, macro_text) in
            [(vec![warning, kept, other], "keeps them when you save as .xlsm"), (vec![dropped, warning], "could not be loaded and were dropped")]
        {
            app.show_open_warnings(&json!({"warnings": warnings}));
            let notice = app.notice.as_ref().unwrap();
            assert!(notice.text.contains(warning), "missing Sheets advisory in {:?}", notice.text);
            assert!(notice.text.contains(macro_text), "missing macro summary in {:?}", notice.text);
            assert!(!notice.text.contains(other), "unexpected warning in {:?}", notice.text);
            assert_eq!(notice.kind, NoticeKind::Warning);
            assert_eq!(notice.action.as_ref().map(|(_, action)| action.as_str()), Some("macros"));
        }
    }
}
