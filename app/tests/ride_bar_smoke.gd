extends SceneTree
## Headless checks of the ride bar's Pause and End ride (R358): labelled, in sight with the bar
## folded, Resume while paused, and ending only once the rider confirms.
## Run: godot --headless --path app -s res://tests/ride_bar_smoke.gd

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	await _pause_and_end()
	if not _failed:
		print("RIDE BAR SMOKE TEST PASSED")
	quit(1 if _failed else 0)


func _pause_and_end() -> void:
	root.gui_embed_subwindows = true
	var screen: Control = Control.new()
	screen.size = Vector2(1024, 640)
	screen.theme = UiTheme.build()
	root.add_child(screen)
	var bar: RideBar = RideBar.new()
	screen.add_child(bar)
	await process_frame
	# Pause and End ride say what they do; ending asks first (R358).
	var pause_button: Button = bar.get("_pause")
	var end_button: Button = bar.get("_end")
	_check(
		pause_button.text == "Pause" and end_button.text == "End ride",
		"labelled: %s, %s" % [pause_button.text, end_button.text]
	)
	bar.show_paused(true)
	_check(pause_button.text == "Resume", "paused, it resumes: %s" % pause_button.text)
	bar.show_paused(false)
	var ended: Array[bool] = []
	var pauses: Array[bool] = []
	bar.end_requested.connect(func() -> void: ended.append(true))
	bar.pause_requested.connect(func() -> void: pauses.append(true))
	var confirm: ConfirmationDialog = bar.get("_confirm_end")
	# Asking pauses the ride; Keep riding goes on again.
	end_button.pressed.emit()
	_check(confirm.visible and pauses.size() == 1, "asking pauses the ride")
	bar.show_paused(true)
	confirm.canceled.emit()
	confirm.hide()
	_check(pauses.size() == 2 and ended.is_empty(), "Keep riding resumes it")
	bar.show_paused(false)
	end_button.pressed.emit()
	_check(confirm.visible and ended.is_empty(), "ending asks first")
	confirm.confirmed.emit()
	confirm.hide()
	_check(ended == [true], "and ends once confirmed")
	bar.show_pause(false)
	_check(not end_button.visible, "no End ride once the ride is over")
	screen.free()


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("RIDE BAR SMOKE TEST FAILED: " + what)
		_failed = true
