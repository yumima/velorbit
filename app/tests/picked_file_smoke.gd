extends SceneTree
## Picked files: a file whose name says it is something else is refused before anything reads
## it, naming the file and what opens instead.

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var routes: PackedStringArray = PackedStringArray(["gpx", "fit"])
	_check(PickedFile.refusal("/rides/Ride.GPX", routes).is_empty(), "a route is opened")
	var refused: String = PickedFile.refusal("/rides/Ride.pdf", routes)
	_check(
		refused.contains("Ride.pdf") and refused.contains(".gpx, .fit"),
		"another file is refused, naming it and what opens instead: " + refused
	)
	_check(not PickedFile.refusal("/rides/Ride", routes).is_empty(), "so is one without extension")
	var extensions: PackedStringArray = PickedFile.course_extensions()
	_check("oqc" in extensions and "oqx" in extensions, "courses and worlds are added as courses")
	_check(PickedFile.course_filters().size() == 5, "the course dialog offers each kind")
	if not _failed:
		print("PICKED FILE SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _check(condition: bool, what: String) -> void:
	if not condition:
		_failed = true
		push_error(what)
