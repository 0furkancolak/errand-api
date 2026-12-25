//! Sending one cell or a whole chapter.

use anyhow::{Result, anyhow};
use gpui::{AppContext, Context, Window};

use super::Workbench;
use super::notices::{show_done, show_error};
use crate::gui::answer_view::AnswerView;
use crate::gui::exchange::{Finished, Job, Purpose, Ticket};
use crate::gui::notebook::{CellId, Run};
use crate::session::Cookies;
use crate::transport::Client;

impl Workbench {
    pub fn send_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.active {
            self.send(id, window, cx);
        }
    }

    /// Sends what is in the cell, saved or not.
    pub fn send(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        self.run = None;
        self.environments.reload();
        self.reveal(id);
        match self.job(id, Purpose::Single) {
            Ok(job) => self.start(id, job, window, cx),
            Err(error) => self.fail(id, &error, cx),
        }
    }

    /// Shows why a request was not sent in the place of its response.
    fn fail(&mut self, id: CellId, error: &anyhow::Error, cx: &mut Context<Self>) {
        if let Some(cell) = self.notebook.cell_mut(id) {
            cell.exchange.fail(error);
        }
        cx.notify();
    }

    /// Sends the cells of the chapter from top to bottom. A failed one does not stop the others.
    pub fn run_chapter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible.is_empty() {
            return show_error("There is no request to run".to_owned(), window, cx);
        }
        self.cancel_all(cx);
        self.environments.reload();
        self.run = Some(Run::new(self.visible.clone()));
        self.continue_run(window, cx);
    }

    fn continue_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.run.as_mut().and_then(Run::next) else { return self.finish_run(window, cx) };
        // The cell may have been deleted while the others ran.
        if self.notebook.cell(id).is_none() {
            return self.continue_run(window, cx);
        }
        self.reveal(id);
        match self.job(id, Purpose::Run) {
            Ok(job) => self.start(id, job, window, cx),
            Err(error) => {
                self.fail(id, &error, cx);
                self.after_cell(id, window, cx);
            }
        }
    }

    fn finish_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.run.take() else { return };
        let summary = format!("{} passed, {} failed", run.passed, run.failed);
        if run.failed > 0 {
            show_error(summary, window, cx);
        } else {
            show_done(summary, Vec::new(), window, cx);
        }
    }

    fn after_cell(&mut self, id: CellId, window: &mut Window, cx: &mut Context<Self>) {
        let failed = self.notebook.cell(id).is_some_and(|cell| cell.failed());
        if let Some(run) = &mut self.run {
            run.count(failed);
            self.continue_run(window, cx);
        }
        cx.notify();
    }

    fn job(&self, id: CellId, purpose: Purpose) -> Result<Job> {
        let cell = self.notebook.cell(id).ok_or_else(|| anyhow!("the request was deleted"))?;
        let variables = match self.environments.current().map(|environment| &environment.variables) {
            Some(Ok(variables)) => variables.clone(),
            Some(Err(error)) => return Err(anyhow!("{error}")),
            None => Default::default(),
        };
        let cookies = (self.cookies == Cookies::Keep).then(|| self.session.cookies.clone());
        let saved = cell.saved.as_ref().filter(|_| self.options.keeps_history());
        Ok(Job {
            client: Client::new(self.options.limits(), self.options.redirects()).with_cookies(cookies),
            variables: self.session.add_to(variables),
            request: cell.draft.to_request()?,
            purpose,
            history: saved.map(|saved| (self.workspace.history(), saved.name.clone())),
        })
    }

    fn start(&mut self, id: CellId, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.notebook.cell_mut(id) else { return };
        let ticket = cell.exchange.start(job.client.clone());
        let work = cx.background_spawn(async move { job.perform() });
        cx.spawn_in(window, async move |workbench, cx| {
            let result = work.await;
            // The window may have been closed in the meantime.
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                workbench.finish(id, ticket, result, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn finish(
        &mut self,
        id: CellId,
        ticket: Ticket,
        result: Result<Finished>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cell) = self.notebook.cell_mut(id) else { return };
        let (answer, captured) = match result {
            Ok(finished) => (Ok(finished.answer), finished.captured),
            Err(error) => (Err(error), Vec::new()),
        };
        if !cell.exchange.finish(ticket, answer) {
            return;
        }
        if let Some(answer) = cell.exchange.answer() {
            let view = self.answers.entry(id).or_insert_with(|| AnswerView::new(id, window, cx));
            view.show(answer, window, cx);
        }
        self.session.keep(&captured);
        self.save_session(window, cx);
        self.after_cell(id, window, cx);
    }

    pub fn cancel(&mut self, id: CellId, cx: &mut Context<Self>) {
        self.run = None;
        if let Some(cell) = self.notebook.cell_mut(id) {
            cell.exchange.cancel();
        }
        cx.notify();
    }

    pub fn cancel_all(&mut self, cx: &mut Context<Self>) {
        self.run = None;
        self.notebook.cancel_all();
        cx.notify();
    }
}
