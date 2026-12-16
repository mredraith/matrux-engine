/// Player actions understood by the application.
///
/// These commands are independent of keyboards, controllers, and other
/// physical input devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCommand {
    MoveLeft,
    MoveRight,
    SoftDrop,
    HardDrop,
    Hold,
    RotateClockwise,
    RotateCounterClockwise,
    Pause,
    Resume,
}
