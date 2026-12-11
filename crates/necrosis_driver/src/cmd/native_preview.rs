use std::{io, path::Path};

#[cfg(not(feature = "native-preview"))]
pub(crate) fn open(_: &Path, _: Option<&str>, _: &[String], _: bool, _: bool) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "build the driver with --features native-preview",
    ))
}

#[cfg(feature = "native-preview")]
pub(crate) fn open(
    path: &Path,
    surface: Option<&str>,
    pulses: &[String],
    color: bool,
    no_open: bool,
) -> io::Result<bool> {
    use necrosis_ui_gpu::{NativeProgram, TextStyle, TextSystem};

    let name = surface.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "native preview requires --surface",
        )
    })?;
    let checked = super::check::check(path, color, super::check::Mode::Web)?;
    let Some((analysis, _)) = checked.analysis else {
        return Ok(false);
    };
    let program = NativeProgram::lower(&analysis, name).map_err(|error| as_io(error.as_ref()))?;
    let initial = pulses
        .iter()
        .map(|pulse| parse_pulse(pulse))
        .collect::<io::Result<Vec<_>>>()?;
    let view = program
        .mount(initial)
        .map_err(|error| as_io(error.as_ref()))?;
    if no_open {
        println!("Native surface {name} mounted successfully");
    } else {
        view.show(
            name,
            TextSystem::with_system_fonts(),
            TextStyle {
                family: "sans-serif",
                font_size: 16.0,
                line_height: 24.0,
                color: [240, 242, 246, 255],
            },
        )
        .map_err(|error| as_io(error.as_ref()))?;
    }
    Ok(true)
}

#[cfg(feature = "native-preview")]
fn parse_pulse(argument: &str) -> io::Result<(&str, necrosis_ui_gpu::PulseValue)> {
    use necrosis_ui_gpu::PulseValue;

    let (path, raw) = argument.split_once('=').ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a native pulse assignment PATH=VALUE",
        )
    })?;
    let value = if let Some(text) = raw.strip_prefix("str:") {
        PulseValue::Text(text.into())
    } else if let Ok(value) = raw.parse::<i64>() {
        PulseValue::Int(value)
    } else if let Ok(value) = raw.parse::<bool>() {
        PulseValue::Bool(value)
    } else {
        PulseValue::Text(raw.into())
    };
    Ok((path, value))
}

#[cfg(feature = "native-preview")]
fn as_io(error: &dyn std::error::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, error.to_string())
}
