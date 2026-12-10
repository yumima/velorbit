extends SceneTree
## Intel Macs start with the renderer their graphics card can draw with (R369): starts the app
## again, told to be such a Mac, and reads the renderer it starts with. Run with --headless.

const PRETEND: String = "VELORBIT_INTEL_MAC_CARDS"
const SETTING: String = "rendering/renderer/rendering_method"
const ANSWER: String = "renderer: "

var _failed: bool = false


func _init() -> void:
	var method: String = ProjectSettings.get_setting(SETTING)
	if "--answer" in OS.get_cmdline_user_args():
		print(ANSWER + method)
		quit()
		return
	_check(method == "forward_plus", "other computers start with the full renderer")
	_check(_started_with("Intel(R) Iris(TM) Plus Graphics 650") == "gl_compatibility", "Intel")
	_check(_started_with("NVIDIA GeForce GT 750M") == "gl_compatibility", "NVIDIA")
	_check(
		_started_with("Intel(R) UHD Graphics 630\nAMD Radeon Pro 5300M") == "forward_plus", "AMD"
	)
	if not _failed:
		print("RENDERER SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## The renderer an Intel Mac with `cards`, one a line, starts with.
func _started_with(cards: String) -> String:
	OS.set_environment(PRETEND, cards)
	var arguments: PackedStringArray = PackedStringArray(
		["--headless", "--path", ProjectSettings.globalize_path("res://")]
	)
	arguments.append_array(["-s", "res://tests/renderer_smoke.gd", "--", "--answer"])
	var output: Array = []
	OS.execute(OS.get_executable_path(), arguments, output, true)
	OS.unset_environment(PRETEND)
	var text: String = output[0] if not output.is_empty() else ""
	for line: String in text.split("\n"):
		if line.begins_with(ANSWER):
			return line.trim_prefix(ANSWER).strip_edges()
	return "nothing: " + text


func _check(ok: bool, message: String) -> void:
	if not ok:
		_failed = true
		push_error(message)
