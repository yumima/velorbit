class_name StravaUploadDialog
extends AcceptDialog
## Uploading a ride to Strava without a Strava key (R354): Velorbit saves the ride's FIT file to
## the Downloads folder, copies its full path and opens Strava's own upload page, where the
## rider picks the file by pasting that path. Strava's page is free on every account; its API
## needs a subscription from whoever owns the key.

const UPLOAD_PAGE: String = "https://www.strava.com/upload/select"

var _file: String = ""
var _file_label: Label = Label.new()
var _paste_steps: Label = Label.new()
## That the ride's pictures (R366) were saved beside the file.
var _pictures: Label
var _status: Label = Label.new()


func _init() -> void:
	title = tr("Upload to Strava")
	ok_button_text = tr("Done")
	min_size = Vector2i(560, 0)
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	rows.add_child(
		_wrapped(tr("velo^orbit saved the ride to your Downloads folder:"), UiTheme.MUTED)
	)
	# A file name, never translated.
	_file_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_file_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
	_file_label.custom_minimum_size = Vector2(520, 0)
	rows.add_child(_file_label)
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.custom_minimum_size = Vector2(520, 0)
	_status.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(_status)
	rows.add_child(
		_wrapped(tr("Strava's upload page is open in your browser. On it:"), UiTheme.MUTED)
	)
	_paste_steps.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_paste_steps.custom_minimum_size = Vector2(520, 0)
	rows.add_child(_paste_steps)
	_pictures = _wrapped(
		tr("The ride's pictures are beside it: add them on Strava with Add photos."), UiTheme.MUTED
	)
	_pictures.hide()
	rows.add_child(_pictures)
	rows.add_child(
		_wrapped(
			tr("Or drag the file from its folder onto Strava's page. Strava does the rest."),
			UiTheme.MUTED
		)
	)
	add_child(rows)
	add_button(tr("Open Strava again"), false, "strava")
	add_button(tr("Show the file"), false, "folder")
	custom_action.connect(_on_action)


func _ready() -> void:
	theme = UiTheme.build()


## Saves the ride at `ride_path` as `title` to the Downloads folder through `orqwa`, then opens
## Strava's upload page and shows how to pick the file there. False when it could not be saved
## (OrqwaApp says why).
func start(orqwa: OrqwaApp, ride_path: String, title: String, with_pictures: bool) -> bool:
	var folder: String = downloads_folder()
	_file = orqwa.export_ride_into(ride_path, folder, title)
	if _file.is_empty():
		return false
	_file_label.text = _file
	_paste_steps.text = _paste_text()
	# Strava takes no pictures with an upload: they go beside the file, for Add photos (R366).
	var pictures: PackedStringArray = PackedStringArray()
	if with_pictures:
		pictures = orqwa.export_ride_pictures(ride_path, folder, title)
	_pictures.visible = not pictures.is_empty()
	DisplayServer.clipboard_set(_file)
	_status.text = tr("The file's full path is copied, ready to paste.")
	OS.shell_open(UPLOAD_PAGE)
	popup_centered()
	return true


## Where Velorbit saves what the rider takes elsewhere: the Downloads folder, else home.
static func downloads_folder() -> String:
	var folder: String = OS.get_system_dir(OS.SYSTEM_DIR_DOWNLOADS)
	return folder if not folder.is_empty() else OS.get_environment("HOME")


## The keys that put a copied path into the browser's file picker, on this system.
static func _paste_text() -> String:
	match OS.get_name():
		"Windows":
			return TranslationServer.translate(
				"1. Click Choose files.\n2. Press Ctrl+V, then Enter."
			)
		"macOS":
			return TranslationServer.translate(
				"1. Click Choose files.\n2. Press Shift+Cmd+G, then Cmd+V, then Return twice."
			)
		"Android":
			return TranslationServer.translate(
				"1. Tap Choose files.\n2. Pick the file in your Downloads folder."
			)
		_:
			return TranslationServer.translate(
				"1. Click Choose files.\n2. Press Ctrl+L, then Ctrl+V, then Enter."
			)


func _on_action(action: StringName) -> void:
	match action:
		"strava":
			DisplayServer.clipboard_set(_file)
			OS.shell_open(UPLOAD_PAGE)
		"folder":
			OS.shell_show_in_file_manager(_file)


static func _wrapped(text: String, color: Color) -> Label:
	var label: Label = Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size = Vector2(520, 0)
	label.add_theme_color_override("font_color", color)
	return label
