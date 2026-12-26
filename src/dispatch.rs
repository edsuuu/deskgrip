//! Fila única: uma thread só, dona do desktop, executa as chamadas na ordem em
//! que chegaram. Aqui moram a ordem das conferências, o número da vista e o lote.

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use crate::domain::cursor;
use crate::domain::frame::{Bitmap, Format};
use crate::domain::keys;
use crate::domain::outline;
use crate::domain::view::{Point, View};
use crate::domain::wait;
use crate::error::{Code, Error};
use crate::log::{Log, Outcome};
use crate::overlay;
use crate::platform::{Chord, Desktop, Found, MAX_CANDIDATES, Scope, Support};
use crate::stop::Stop;
use crate::tools::{self, Args, Output, Shot, Tool};

#[derive(Debug, Clone)]
pub struct Options {
    pub read_only: bool,
    /// No HTTP, vários clientes dividem a vista: todo pixel diz de qual saiu.
    pub require_view: bool,
    pub max_edge: u32,
    pub settle_ms: u64,
    pub cursor_ms: u64,
    /// A tecla de emergência, que `key` recusa.
    pub stop_key: Chord,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            read_only: false,
            require_view: false,
            max_edge: 1568,
            settle_ms: 300,
            cursor_ms: 120,
            stop_key: keys::stop_chord(keys::STOP_COMBO).expect("atalho válido"),
        }
    }
}

pub struct Job {
    pub tool: String,
    pub args: Args,
    /// Se o cliente desistiu da chamada ou fechou a conexão.
    pub cancelled: Box<dyn Fn() -> bool + Send>,
    pub reply: oneshot::Sender<Reply>,
}

pub struct Picture {
    pub bytes: Vec<u8>,
    pub format: Format,
    pub width: u32,
    pub height: u32,
}

pub struct Reply {
    pub text: String,
    pub image: Option<Picture>,
    /// O código do erro, quando a chamada falhou.
    pub failed: Option<Code>,
}

/// O que as ferramentas enxergam.
pub struct Ctx {
    pub desktop: Box<dyn Desktop>,
    pub stop: Stop,
    pub options: Options,
    view: Option<View>,
    view_id: u64,
    /// A última imagem enviada, reduzida; some quando algo age ou a vista muda.
    seen: Option<Bitmap>,
    cancelled: Box<dyn Fn() -> bool + Send>,
}

impl Ctx {
    /// Conferida antes de cada pedaço, passo e volta de uma ação longa.
    pub fn check_stop(&self) -> Result<(), Error> {
        if self.stop.is_set() {
            return Err(Error::new(
                Code::Stopped,
                "parada de emergência ativa; só a pessoa retoma, com `deskgrip resume`",
            ));
        }
        if (self.cancelled)() {
            return Err(Error::new(Code::Stopped, "o cliente cancelou a chamada"));
        }
        Ok(())
    }

    /// A vista atual; antes da primeira imagem, o monitor principal.
    pub fn view(&mut self) -> Result<View, Error> {
        if let Some(view) = self.view {
            return Ok(view);
        }
        let monitors = self.desktop.monitors()?;
        let primary = monitors
            .iter()
            .find(|monitor| monitor.primary)
            .ok_or_else(|| Error::new(Code::NotFound, "não achei o monitor principal"))?;
        let view = View::fit(primary.area, primary.capture_scale, self.options.max_edge);
        self.view = Some(view);
        Ok(view)
    }

    pub fn set_view(&mut self, view: View) {
        self.view = Some(view);
        self.view_id += 1;
        self.seen = None;
    }

    pub fn describe_view(&mut self) -> Result<String, Error> {
        let view = self.view()?;
        Ok(format!(
            "vista {} · imagem {}x{}",
            self.view_id, view.width, view.height
        ))
    }

    /// O ponto em pixels da vista.
    pub fn describe_point(&mut self, point: Point) -> Result<String, Error> {
        let pixel = self.view()?.to_image(point);
        Ok(pixel.map_or_else(
            || "fora da vista".to_owned(),
            |(x, y)| format!("{},{}", x.floor(), y.floor()),
        ))
    }

    /// Onde agir: `x` e `y` pela vista, ou o centro do elemento em `target`.
    pub fn point(&mut self, place: &Args, scope: &Scope) -> Result<Point, Error> {
        let view = self.view()?;
        if let Some(target) = tools::text(place, "target") {
            return self.point_of(view, scope, target);
        }
        let axis = |name: &str| tools::number(place, name).unwrap_or(-1.0);
        let (x, y) = (axis("x"), axis("y"));
        if !(0.0..f64::from(view.width)).contains(&x) || !(0.0..f64::from(view.height)).contains(&y)
        {
            return Err(Error::invalid(format!(
                "{x},{y} está fora da imagem atual, de {}x{}",
                view.width, view.height
            )));
        }
        Ok(view.to_desktop(x, y))
    }

    /// O elemento do seletor, que precisa servir a um só.
    pub fn only(&mut self, scope: &Scope, target: &str) -> Result<Found, Error> {
        let view = self.view()?;
        let mut found = self.desktop.locate(scope, target)?;
        match found.as_slice() {
            [] => Err(Error::new(
                Code::NotFound,
                format!("nenhum elemento em `{target}`"),
            )),
            [_] => Ok(found.remove(0)),
            several => {
                let candidates: Vec<String> = several
                    .iter()
                    .take(MAX_CANDIDATES)
                    .map(|element| {
                        let place = outline::place(element.bounds, &view);
                        format!("{} \"{}\" {place}", element.role, element.name)
                    })
                    .collect();
                Err(Error::new(
                    Code::Ambiguous,
                    format!(
                        "`{target}` serve a {} elementos: {}",
                        several.len(),
                        candidates.join("; ")
                    ),
                ))
            }
        }
    }

    fn point_of(&mut self, view: View, scope: &Scope, target: &str) -> Result<Point, Error> {
        let center = self
            .only(scope, target)?
            .bounds
            .map(|bounds| bounds.center())
            .ok_or_else(|| {
                Error::new(
                    Code::Unsupported,
                    format!("`{target}` não tem posição na tela; use `element` com `press`"),
                )
            })?;
        if view.to_image(center).is_none() {
            return Err(Error::new(
                Code::NotFound,
                format!("`{target}` existe, mas está fora da vista atual; peça outra `screen`"),
            ));
        }
        Ok(center)
    }

    /// Leva o ponteiro e avisa a janela do cursor.
    pub fn move_pointer(&mut self, to: Point) -> Result<(), Error> {
        self.desktop.move_pointer(to)?;
        overlay::move_to(to);
        Ok(())
    }

    /// Os pixels da vista atual, no tamanho em que o cliente os vê.
    fn frame(&mut self) -> Result<Bitmap, Error> {
        let view = self.view()?;
        // O cursor ainda andando contaria como mudança na tela.
        overlay::rest();
        self.desktop
            .capture(view.area)?
            .resize(view.width, view.height)
    }

    /// A vista agora, reduzida para comparar com outra.
    pub fn glance(&mut self) -> Result<Bitmap, Error> {
        self.frame()?.thumbnail()
    }

    /// De onde contar uma mudança: a última imagem que o cliente recebeu, ou
    /// agora, se algo agiu depois dela.
    pub fn last_seen(&mut self) -> Result<Bitmap, Error> {
        match self.seen.clone() {
            Some(seen) => Ok(seen),
            None => self.glance(),
        }
    }

    /// Enquanto não houver prova de que o clique atravessa, a janela do cursor
    /// sai da frente.
    pub fn with_cursor_hidden<T>(
        &mut self,
        action: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if overlay::click_through() {
            return action(self);
        }
        overlay::hide();
        let result = action(self);
        overlay::show();
        result
    }

    fn check_view(&self, tool: &Tool, args: &Args) -> Result<(), Error> {
        let wanted = tools::number(args, "view").map(|view| view as u64);
        if wanted.is_some_and(|wanted| wanted != self.view_id) {
            return Err(Error::invalid(format!(
                "a vista atual é a {}; peça uma nova `screen` antes de usar pixels",
                self.view_id
            )));
        }
        if wanted.is_none() && self.options.require_view && tool.uses_pixels(args) {
            return Err(Error::invalid(format!(
                "falta `view`, o número da vista de onde saíram os pixels; a atual é a {}",
                self.view_id
            )));
        }
        Ok(())
    }

    /// O que impede a chamada, na ordem do contrato. `status` responde sempre.
    fn check_allowed(&mut self, tool: &Tool, args: &Args) -> Result<(), Error> {
        if tool.name == "status" {
            return Ok(());
        }
        self.check_stop()?;
        let acts = tool.acts_with(args);
        if acts && self.options.read_only {
            return Err(Error::new(
                Code::ReadOnly,
                format!(
                    "`{}` age, e o servidor foi aberto com --read-only",
                    tool.name
                ),
            ));
        }
        let session = self.desktop.session();
        if session.locked {
            return Err(Error::new(
                Code::Locked,
                "a tela está bloqueada; a pessoa precisa desbloquear",
            ));
        }
        let missing = session.capabilities.into_iter().find(|capability| {
            capability.tool == tool.name && capability.support == Support::Unavailable
        });
        if let Some(missing) = missing {
            return Err(Error::new(
                Code::Unsupported,
                format!("`{}` não funciona aqui: {}", tool.name, missing.note),
            ));
        }
        if let Some(blocker) = session.blocker.filter(|_| acts) {
            return Err(Error::new(
                Code::BlockedBySystem,
                format!("o sistema está pedindo senha ({blocker}); só a pessoa responde"),
            ));
        }
        Ok(())
    }

    /// Uma ferramenta só, sem imagem. Se a ação falhar no meio, solta tudo.
    fn step(&mut self, tool: &Tool, args: &Args) -> Result<Output, Error> {
        self.check_allowed(tool, args)?;
        if tool.acts_with(args) {
            self.seen = None;
        }
        let result = tools::run(self, tool, args);
        if result.is_err() && tool.acts_with(args) {
            self.desktop.release_all();
        }
        result
    }

    fn picture(&mut self, shot: Shot) -> Result<Picture, Error> {
        self.check_stop()?;
        let view = self.view()?;
        let pointer = shot.cursor.then(|| self.desktop.pointer()).transpose()?;
        let on_screen = pointer.is_some_and(is_shown_at);
        if pointer.is_none() {
            overlay::hide();
        }
        let bitmap = self.frame();
        overlay::show();
        let mut bitmap = bitmap?;
        self.seen = Some(bitmap.thumbnail()?);
        if !on_screen && let Some((x, y)) = pointer.and_then(|pointer| view.to_image(pointer)) {
            cursor::draw(&mut bitmap, x, y);
        }
        Ok(Picture {
            bytes: bitmap.encode(shot.format)?,
            format: shot.format,
            width: view.width,
            height: view.height,
        })
    }

    /// Espera em passos curtos, com a parada conferida a cada um.
    pub fn settle(&self, milliseconds: u64) -> Result<(), Error> {
        wait::pause(
            Duration::from_millis(milliseconds),
            std::thread::sleep,
            || self.check_stop(),
        )
    }

    fn settle_ms(&self, args: &Args) -> u64 {
        tools::number(args, "settle_ms").map_or(self.options.settle_ms, |wait| wait as u64)
    }
}

pub struct Dispatcher {
    ctx: Ctx,
    log: Log,
}

impl Dispatcher {
    pub fn new(desktop: Box<dyn Desktop>, stop: Stop, log: Log, options: Options) -> Self {
        Self {
            ctx: Ctx {
                desktop,
                stop,
                options,
                view: None,
                view_id: 0,
                seen: None,
                cancelled: Box::new(|| false),
            },
            log,
        }
    }

    /// Atende a fila até o servidor fechar, e então solta o que estiver apertado.
    pub fn run(mut self, jobs: Receiver<Job>) {
        for job in jobs {
            if (job.cancelled)() {
                continue;
            }
            self.ctx.cancelled = job.cancelled;
            let reply = self.call(&job.tool, &job.args);
            // Quem pediu pode ter ido embora.
            let _ = job.reply.send(reply);
        }
        self.ctx.desktop.release_all();
    }

    pub fn call(&mut self, name: &str, args: &Args) -> Reply {
        let started = Instant::now();
        let before = (self.ctx.view, self.ctx.view_id);
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| self.execute(name, args)))
            .unwrap_or_else(|_| {
                self.ctx.desktop.release_all();
                overlay::show();
                Err(Error::new(Code::Platform, "erro inesperado na biblioteca"))
            });
        let reply = result.unwrap_or_else(|error| Reply {
            text: error.to_string(),
            image: None,
            failed: Some(error.code),
        });
        // Sem imagem nova, os pixels que o cliente tem continuam sendo os da vista de antes.
        if reply.failed.is_some() && reply.image.is_none() {
            (self.ctx.view, self.ctx.view_id) = before;
        }
        let outcome = Outcome {
            code: reply.failed,
            chars: reply.text.chars().count(),
            image: reply
                .image
                .as_ref()
                .map(|image| (image.width, image.height)),
        };
        self.log.append(name, args, outcome, started.elapsed());
        reply
    }

    fn execute(&mut self, name: &str, args: &Args) -> Result<Reply, Error> {
        let tool = tools::find(name)?;
        tool.check(args)?;
        self.ctx.check_view(tool, args)?;
        if tool.name == "batch" {
            return self.batch(tool, args);
        }
        let output = self.ctx.step(tool, args)?;
        if !tool.acts_with(args) {
            let image = output.shot.map(|shot| self.ctx.picture(shot)).transpose()?;
            return Ok(Reply {
                text: output.text,
                image,
                failed: None,
            });
        }
        if !wants_image(tool, args) {
            return Ok(Reply {
                text: output.text,
                image: None,
                failed: None,
            });
        }
        match self.after_acting(args) {
            Ok((view, image)) => Ok(Reply {
                text: format!("{} · {view}", output.text),
                image: Some(image),
                failed: None,
            }),
            // Quem lê só o erro repetiria uma ação que já aconteceu.
            Err(error) => Err(Error::new(
                error.code,
                format!(
                    "a ação já foi feita ({}); a imagem falhou: {}",
                    output.text, error.message
                ),
            )),
        }
    }

    fn after_acting(&mut self, args: &Args) -> Result<(String, Picture), Error> {
        self.ctx.check_stop()?;
        self.ctx.settle(self.ctx.settle_ms(args))?;
        let image = self.ctx.picture(Shot {
            cursor: true,
            format: Format::Jpeg,
        })?;
        Ok((self.ctx.describe_view()?, image))
    }

    /// Uma linha por passo e uma imagem só, no fim.
    fn batch(&mut self, tool: &Tool, args: &Args) -> Result<Reply, Error> {
        self.ctx.check_allowed(tool, args)?;
        let stop_on_error = tools::flag(args, "stop_on_error").unwrap_or(true);
        let steps = tools::list(args, "actions");
        let mut lines = Vec::new();
        let mut failed = None;
        let mut stopped = false;
        for (index, step) in steps.iter().filter_map(|step| step.as_object()).enumerate() {
            let name = tools::text(step, "tool").unwrap_or_default();
            let error = match self.batch_step(name, tools::object(step, "args")) {
                Ok(text) => {
                    lines.push(format!("{}. {name}: {text}", index + 1));
                    continue;
                }
                Err(error) => error,
            };
            lines.push(format!("{}. {name}: {error}", index + 1));
            failed.get_or_insert(error.code);
            stopped = error.code == Code::Stopped;
            if stopped || stop_on_error {
                if index + 1 < steps.len() {
                    lines.push(format!("não rodaram: {} a {}", index + 2, steps.len()));
                }
                break;
            }
        }
        let mut image = None;
        if wants_image(tool, args) && !stopped {
            match self.after_acting(args) {
                Ok((view, picture)) => {
                    lines.push(view);
                    image = Some(picture);
                }
                Err(error) => {
                    failed.get_or_insert(error.code);
                    lines.push(format!("a imagem falhou: {error}"));
                }
            }
        }
        Ok(Reply {
            text: lines.join("\n"),
            image,
            failed,
        })
    }

    fn batch_step(&mut self, name: &str, args: &Args) -> Result<String, Error> {
        let tool = tools::find(name)?;
        tool.check(args)?;
        if args.contains_key("view") {
            return Err(Error::invalid("num lote, `view` vai no lote, não no passo"));
        }
        let output = self.ctx.step(tool, args)?;
        if args.contains_key("settle_ms") {
            self.ctx.settle(self.ctx.settle_ms(args))?;
        }
        Ok(output.text)
    }
}

/// Se a janela do cursor está no ponteiro. A pessoa pode ter mexido o mouse desde
/// a última ação: aí a janela vai até ele. A posição lida vem arredondada.
fn is_shown_at(pointer: Point) -> bool {
    let is_near = || {
        overlay::rest()
            .is_some_and(|tip| (tip.x - pointer.x).abs() < 2.0 && (tip.y - pointer.y).abs() < 2.0)
    };
    if !overlay::available() {
        return false;
    }
    if is_near() {
        return true;
    }
    overlay::move_to(pointer);
    is_near()
}

fn wants_image(tool: &Tool, args: &Args) -> bool {
    tool.returns_image_after_acting() && tools::flag(args, "screen").unwrap_or(true)
}
