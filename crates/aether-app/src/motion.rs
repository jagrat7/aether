use rune::Spring;

pub const SNAP: Spring = Spring::new(0.18, 0.00);
pub const SETTLE: Spring = Spring::new(0.32, 0.12);
pub const POP: Spring = Spring::new(0.28, 0.28);
pub const COLOR: Spring = Spring::new(0.26, 0.00);
/// Quattro's popups and menu (`popIn`, 130 ms).
pub const POPUP: Spring = Spring::new(0.14, 0.00);
/// An intro's cover fading off its first frame (`BackgroundIntro.qml`, 420 ms).
pub const COVER: Spring = Spring::new(0.42, 0.00);
/// btop's graph bars and meters easing to a new sample (450 ms).
pub const METER: Spring = Spring::new(0.45, 0.00);
