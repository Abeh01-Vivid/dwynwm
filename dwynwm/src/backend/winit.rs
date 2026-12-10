//! Nested development backend built on Smithay's Winit backend.

use std::error::Error;
use std::time::Duration;

use smithay::{
    backend::{
        egl::context::GlAttributes,
        renderer::{
            damage::OutputDamageTracker, element::surface::WaylandSurfaceRenderElement,
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent, WinitEventLoop, WinitGraphicsBackend},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::EventLoop,
        winit::{dpi::LogicalSize, window::WindowAttributes},
    },
    utils::{Rectangle, Transform},
};
use tracing::{debug, error, info, warn};

use crate::state::Dwynwm;

/// Sets the environment variable used to remember that DwynWM restarted itself
/// with Mesa's software renderer.
pub const SOFTWARE_FALLBACK_ENV: &str = "DWYNMWM_SOFTWARE_FALLBACK";

/// A created but not yet registered nested backend.
pub struct NestedBackend {
    backend: WinitGraphicsBackend<GlesRenderer>,
    winit: WinitEventLoop,
    output: Output,
    damage_tracker: OutputDamageTracker,
    rendered_first_frame: bool,
}

/// Creates the nested Winit window and OpenGL ES renderer.
///
/// This is separate from [`register`] so startup can detect an unusable EGL
/// configuration before it creates the compositor socket.
pub fn create() -> Result<NestedBackend, winit::Error> {
    if std::env::var_os(SOFTWARE_FALLBACK_ENV).is_some()
        && std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some()
    {
        warn!("no compatible hardware EGL configuration; using Mesa software rendering");
    }

    let attributes = WindowAttributes::default()
        .with_title("DwynWM")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_visible(false);
    let gl_attributes = |version| GlAttributes {
        version,
        profile: None,
        debug: cfg!(debug_assertions),
        vsync: false,
    };

    // Smithay defaults to an OpenGL ES 3 context. Some older drivers (for
    // example Gen5 Intel) only expose OpenGL ES 2 configs, so retry with the
    // lower version instead of failing to start.
    let (backend, winit) = match winit::init_from_attributes_with_gl_attr::<GlesRenderer>(
        attributes.clone(),
        gl_attributes((3, 0)),
    ) {
        Ok(backend) => backend,
        Err(winit::Error::Egl(smithay::backend::egl::Error::NoAvailablePixelFormat)) => {
            warn!("no OpenGL ES 3 EGL config available; retrying with OpenGL ES 2");
            winit::init_from_attributes_with_gl_attr::<GlesRenderer>(
                attributes,
                gl_attributes((2, 0)),
            )
            .map_err(|error| {
                error!(%error, "OpenGL ES 2 fallback failed as well");
                error
            })?
        }
        Err(error) => return Err(error),
    };

    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };

    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "DwynWM".to_string(),
            model: "Nested".to_string(),
        },
    );

    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);

    let damage_tracker = OutputDamageTracker::from_output(&output);

    // Keep the window hidden until EGL initialization has succeeded, so a
    // failed configuration attempt does not flash an empty window.
    backend.window().set_visible(true);
    backend.window().request_redraw();

    Ok(NestedBackend {
        backend,
        winit,
        output,
        damage_tracker,
        rendered_first_frame: false,
    })
}

/// Registers the nested backend's output and event source with the compositor.
pub fn register(
    event_loop: &mut EventLoop<Dwynwm>,
    state: &mut Dwynwm,
    nested: NestedBackend,
) -> Result<(), Box<dyn Error>> {
    let NestedBackend {
        mut backend,
        winit,
        output,
        mut damage_tracker,
        mut rendered_first_frame,
    } = nested;

    let _global = output.create_global::<Dwynwm>(&state.display_handle);
    state.space.map_output(&output, (0, 0));
    state.output = Some(output.clone());

    event_loop
        .handle()
        .insert_source(winit, move |event, _, state: &mut Dwynwm| match event {
            WinitEvent::Resized { size, .. } => {
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
                damage_tracker = OutputDamageTracker::from_output(&output);
            }
            WinitEvent::Input(event) => {
                state.process_input_event(event);
            }
            WinitEvent::Redraw => {
                let size = backend.window_size();
                let damage = Rectangle::from_size(size);

                {
                    let (renderer, mut framebuffer) = match backend.bind() {
                        Ok(bound) => bound,
                        Err(bind_error) => {
                            error!(%bind_error, "failed to bind the nested framebuffer");
                            state.request_exit();
                            return;
                        }
                    };

                    let render_result = smithay::desktop::space::render_output::<
                        _,
                        WaylandSurfaceRenderElement<GlesRenderer>,
                        _,
                        _,
                    >(
                        &output,
                        renderer,
                        &mut framebuffer,
                        1.0,
                        0,
                        [&state.space],
                        &[],
                        &mut damage_tracker,
                        [0.08, 0.08, 0.10, 1.0],
                    );

                    if let Err(render_error) = render_result {
                        error!(%render_error, "failed to render the nested output");
                        state.request_exit();
                        return;
                    }

                    if !rendered_first_frame {
                        debug!("rendered the first nested frame");
                        rendered_first_frame = true;
                    }
                }

                if let Err(submit_error) = backend.submit(Some(&[damage])) {
                    error!(%submit_error, "failed to submit the nested frame");
                    state.request_exit();
                    return;
                }

                state.space.elements().for_each(|window| {
                    window.send_frame(&output, state.uptime(), Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    });
                });

                state.space.refresh();
                state.popups.cleanup();

                if let Err(flush_error) = state.display_handle.flush_clients() {
                    warn!(%flush_error, "failed to flush Wayland clients");
                }

                // The nested backend is driven by redraw requests. The native
                // backend will schedule frames from damage instead.
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => {
                info!("nested output window was closed");
                state.request_exit();
            }
            _ => {}
        })?;

    Ok(())
}
