class_name FrameWatch
extends RefCounted
## Tells when a ride's frames stay below 60 fps (R43), and how long they take. The start is left
## out: shaders compile and the world uploads then, as in the benchmark's warm-up (ADR 0034).

## The frame budget of 60 fps, with some tolerance.
const BUDGET_S: float = 1.0 / 60.0 * 1.15
const SLOW_FOR_S: float = 10.0
## Time left out after the 3D world comes up: a passing slow start must not cost a rider 3D.
const WARM_UP_S: float = 15.0

var _warm_up: float = WARM_UP_S
var _average: float = 0.0
var _slow_for: float = 0.0
var _slow_frames: int = 0


## Starts over, warm-up included: a new ride, 3D back on, or the window in front again.
func reset() -> void:
	_warm_up = WARM_UP_S
	_restart()


## Takes a frame of `delta` seconds. The mean frame time once frames were slow for long enough,
## after which it starts counting again, else 0.
func frame(delta: float) -> float:
	if _warm_up > 0.0:
		_warm_up -= delta
		return 0.0
	_average = lerpf(_average if _average > 0.0 else delta, delta, 0.05)
	if _average <= BUDGET_S:
		_slow_for = 0.0
		_slow_frames = 0
		return 0.0
	_slow_for += delta
	_slow_frames += 1
	if _slow_for <= SLOW_FOR_S:
		return 0.0
	var mean: float = _slow_for / _slow_frames
	_restart()
	return mean


func _restart() -> void:
	_average = 0.0
	_slow_for = 0.0
	_slow_frames = 0
