//! Hexagonal boundary ports isolating pure domain logic from Windows 11 OS,
//! COM, Shell, sensor, WinHTTP, and clock adapters.

pub mod clock;
pub mod file_ops;
pub mod http;
pub mod icon;
pub mod sensor;
pub mod window;

pub use clock::{Clock, FakeClock, SystemClock};
pub use file_ops::{DeleteMode, FileEntry, FileOps, LaunchRequest, LaunchTarget};
pub use http::{
    DEFAULT_HTTP_TIMEOUT_MS, DEFAULT_MAX_HTTP_RESPONSE_BYTES, HttpRequest, HttpResponse,
    HttpTransport,
};
pub use icon::{IconBitmap, IconProvider, IconQuery, IconTarget};
pub use sensor::{SensorSample, SensorSource, SensorTopic};
pub use window::{WindowHost, WindowRole, WindowSpec, WindowZOrder};
