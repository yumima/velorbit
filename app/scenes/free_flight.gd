class_name FreeFlight
extends RefCounted
## Flies the free camera of a simulated ride (#78) with the keys held: the arrows move it, with
## Shift they turn it, R and F take it up and down.

const FREE_TURN: float = 1.2
## Simulated free camera (#53): m/s, radians per mouse pixel and Shift-arrow radians/s.
const FREE_SPEED: float = 25.0


## Moves `camera` for a frame of `delta` seconds, `speed` times as fast as usual.
static func fly(camera: Camera3D, speed: float, delta: float) -> void:
	var looking: bool = Input.is_key_pressed(KEY_SHIFT)
	if looking:
		# Look around: left and right turn, up and down tilt.
		var turned: Vector3 = camera.rotation
		turned.y += (_held(KEY_LEFT) - _held(KEY_RIGHT)) * FREE_TURN * delta
		turned.x = clampf(
			turned.x + (_held(KEY_UP) - _held(KEY_DOWN)) * FREE_TURN * delta, -1.5, 1.5
		)
		turned.z = 0.0
		camera.rotation = turned
	var move: Vector3 = Vector3(0.0, _held(KEY_R) - _held(KEY_F), 0.0)
	if not looking:
		move.x = _held(KEY_RIGHT) - _held(KEY_LEFT)
		move.z = _held(KEY_DOWN) - _held(KEY_UP)
	if move == Vector3.ZERO:
		return
	camera.position += camera.basis * move.normalized() * FREE_SPEED * speed * delta


## 1 while `key` is held, else 0.
static func _held(key: Key) -> float:
	return 1.0 if Input.is_physical_key_pressed(key) else 0.0
