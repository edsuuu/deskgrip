//! Janelas e programas do Windows direto pelo gerenciador de janelas. A lista da
//! `xa11y` pergunta a cada programa pela acessibilidade, e a primeira leitura
//! leva 20 s na máquina de teste.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HWND, LPARAM,
    RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::System::Threading::{
    GetProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, PostMessageW, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetWindowPos, ShowWindowAsync, WM_CLOSE,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::error::{Code, Error};
use crate::platform::{Rect, WindowAction, WindowInfo};

/// Quanto esperar a janela atender ao pedido.
const LIMIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);

fn failed(error: windows::core::Error) -> Error {
    let code = match error.code() {
        code if code == ERROR_ACCESS_DENIED.to_hresult() => Code::BlockedBySystem,
        code if code == ERROR_FILE_NOT_FOUND.to_hresult()
            || code == ERROR_PATH_NOT_FOUND.to_hresult() =>
        {
            Code::NotFound
        }
        _ => Code::Platform,
    };
    Error::new(code, error.message())
}

/// As janelas visíveis e com título, da frente para trás.
pub fn list() -> Result<Vec<WindowInfo>, Error> {
    /// SAFETY: `list` é o endereço do vetor abaixo, que vive durante a enumeração.
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
        list.push(window);
        true.into()
    }

    let mut handles: Vec<HWND> = Vec::new();
    let list = LPARAM(&raw mut handles as isize);
    // SAFETY: a chamada só volta depois de percorrer as janelas, com `handles` vivo.
    unsafe { EnumWindows(Some(collect), list) }.map_err(failed)?;
    // SAFETY: as duas só devolvem um identificador.
    let (front, shell) = unsafe { (GetForegroundWindow(), GetShellWindow()) };
    Ok(handles
        .into_iter()
        .filter(|window| *window != shell && is_shown(*window))
        .filter_map(|window| {
            let title = title(window);
            let pid = owner(window);
            if title.is_empty() || pid == std::process::id() {
                return None;
            }
            Some(WindowInfo {
                id: id(window),
                app: program(pid).unwrap_or_else(|| title.clone()),
                pid,
                title,
                bounds: Some(rect(frame(window).ok()?)),
                focused: window == front,
                // SAFETY: aceita qualquer identificador, inclusive de janela já fechada.
                minimized: unsafe { IsIconic(window) }.as_bool(),
            })
        })
        .collect())
}

/// O mesmo texto que a `xa11y` põe em `stable_id`.
fn id(window: HWND) -> String {
    format!("hwnd:{:#x}", window.0 as usize)
}

fn handle(id: &str) -> Result<HWND, Error> {
    id.strip_prefix("hwnd:0x")
        .and_then(|digits| usize::from_str_radix(digits, 16).ok())
        .map(|value| HWND(value as *mut _))
        .ok_or_else(|| Error::invalid(format!("`{id}` não é o id de uma janela")))
}

/// Visível e não escondida pelo sistema, como as de outra área de trabalho.
fn is_shown(window: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: `cloaked` vive até o fim da chamada, com o tamanho informado.
    unsafe {
        let read = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        IsWindowVisible(window).as_bool() && (read.is_err() || cloaked == 0)
    }
}

fn title(window: HWND) -> String {
    let mut text = [0; 512];
    // SAFETY: a chamada escreve no máximo o tamanho do vetor.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

/// Num aplicativo da loja, o dono é o programa de dentro, não a moldura.
fn owner(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` vive até o fim das chamadas.
    unsafe {
        let inner = FindWindowExW(
            Some(window),
            None,
            w!("Windows.UI.Core.CoreWindow"),
            PCWSTR::null(),
        );
        GetWindowThreadProcessId(inner.unwrap_or(window), Some(&mut pid));
    }
    pid
}

/// O nome do executável, sem a extensão.
fn program(pid: u32) -> Option<String> {
    let mut path = [0; 1024];
    let mut length = path.len() as u32;
    // SAFETY: o processo aberto aqui é fechado aqui, e `length` diz o tamanho do vetor.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        read.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let stem = std::path::Path::new(&path).file_stem()?;
    Some(stem.to_string_lossy().into_owned())
}

/// O que se vê da janela, sem a borda invisível que o Windows soma em volta.
fn frame(window: HWND) -> Result<RECT, Error> {
    let mut area = RECT::default();
    // SAFETY: `area` vive até o fim da chamada, com o tamanho informado.
    let read = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut area).cast(),
            size_of::<RECT>() as u32,
        )
    };
    read.or_else(|_| whole(window).map(|whole| area = whole))
        .map_err(failed)?;
    Ok(area)
}

fn whole(window: HWND) -> windows::core::Result<RECT> {
    let mut area = RECT::default();
    // SAFETY: `area` vive até o fim da chamada, que só escreve nela.
    unsafe { GetWindowRect(window, &mut area) }.map(|()| area)
}

fn rect(area: RECT) -> Rect {
    Rect::new(
        f64::from(area.left),
        f64::from(area.top),
        f64::from(area.right - area.left),
        f64::from(area.bottom - area.top),
    )
}

/// Pede e espera a janela atender: o pedido vai para a fila do outro programa.
pub fn act(window: &WindowInfo, action: WindowAction) -> Result<(), Error> {
    let target = handle(&window.id)?;
    let ask = |command| {
        // SAFETY: aceita qualquer identificador, inclusive de janela já fechada.
        let _ = unsafe { ShowWindowAsync(target, command) };
    };
    // SAFETY: as três só leem o estado, também de janela já fechada.
    let (is_minimized, is_maximized, is_front) = unsafe {
        (
            || IsIconic(target).as_bool(),
            || IsZoomed(target).as_bool(),
            || GetForegroundWindow() == target,
        )
    };
    match action {
        WindowAction::Focus => {
            if is_minimized() {
                ask(SW_RESTORE);
            }
            wait_for(|| {
                // O Windows só troca a janela da frente a pedido de quem fez a última
                // entrada, e o deskgrip quase nunca está na frente. Um movimento de
                // mouse de zero pixel conta como entrada e não mexe em nada.
                let nothing = INPUT {
                    r#type: INPUT_MOUSE,
                    ..Default::default()
                };
                // SAFETY: a entrada vive até o fim da chamada, e a segunda aceita
                // qualquer identificador. O Windows ainda pode recusar.
                unsafe {
                    SendInput(&[nothing], size_of::<INPUT>() as i32);
                    let _ = SetForegroundWindow(target);
                }
                is_front()
            })
        }
        WindowAction::Minimize => {
            ask(SW_MINIMIZE);
            wait_for(is_minimized)
        }
        WindowAction::Maximize => {
            ask(SW_MAXIMIZE);
            wait_for(is_maximized)
        }
        WindowAction::Restore => {
            ask(SW_RESTORE);
            wait_for(|| !is_minimized())
        }
        // SAFETY: a mensagem não leva ponteiro.
        WindowAction::Close => unsafe {
            PostMessageW(Some(target), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(failed)
        },
        WindowAction::Move(to) => {
            let (visible, whole) = (frame(target)?, whole(target).map_err(failed)?);
            let (x, y) = (
                to.x as i32 - (visible.left - whole.left),
                to.y as i32 - (visible.top - whole.top),
            );
            // SAFETY: só números, e aceita qualquer identificador.
            unsafe {
                SetWindowPos(
                    target,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .map_err(failed)
        }
        WindowAction::Resize(size) => {
            let (visible, whole) = (rect(frame(target)?), rect(whole(target).map_err(failed)?));
            let (width, height) = (
                size.width + whole.width - visible.width,
                size.height + whole.height - visible.height,
            );
            // SAFETY: só números, e aceita qualquer identificador.
            unsafe {
                SetWindowPos(
                    target,
                    None,
                    0,
                    0,
                    width as i32,
                    height as i32,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }
            .map_err(failed)
        }
    }
}

fn wait_for(done: impl Fn() -> bool) -> Result<(), Error> {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > LIMIT {
            return Err(Error::new(
                Code::BlockedBySystem,
                "o Windows não deixou, ou a janela não respondeu; ela pode ter privilégio maior",
            ));
        }
        std::thread::sleep(POLL);
    }
    Ok(())
}

/// Abre pelo shell, que conhece nome, caminho e atalho. O filho não herda a
/// saída padrão, que é o protocolo. Sem processo novo, devolve `None`.
pub fn launch(program: &str, arguments: &str) -> Result<Option<u32>, Error> {
    let (program, arguments) = (HSTRING::from(program), HSTRING::from(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: os textos vivem até o fim da chamada, e o processo devolvido é fechado aqui.
    unsafe {
        ShellExecuteExW(&mut info).map_err(failed)?;
        if info.hProcess.is_invalid() {
            return Ok(None);
        }
        let pid = GetProcessId(info.hProcess);
        let _ = CloseHandle(info.hProcess);
        Ok(Some(pid))
    }
}
