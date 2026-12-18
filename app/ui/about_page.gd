class_name AboutPage
extends VBoxContainer
## What ORQWA is, on the settings' About tab (R83): its version and the branch and commit it
## is built from (R130), whether a newer one is out (R99), its licence and where its source
## code is, and the licence notices of everything built into the app, each with its full text.

const WORDMARK: Texture2D = preload("res://assets/brand/velorbit-wordmark-dark.svg")

var _version: Label = Label.new()
var _copy: Button = Button.new()
var _orqwa: OrqwaApp
## Looking for a newer ORQWA at start-up, on this computer (R99), and right now.
var _check_at_start: CheckBox = CheckBox.new()
## Installing what it finds without asking (R345).
var _auto_update: CheckBox = CheckBox.new()
var _check_now: Button = Button.new()
var _update_status: Label = Label.new()
var _uninstall: Button = Button.new()
var _desktop: DesktopInstall = DesktopInstall.new()
var _engine: Label = Label.new()
var _free: Label = Label.new()
## The parts of the app with a notice, and the selected part's notice.
var _parts: ItemList = ItemList.new()
var _notice: TextEdit = TextEdit.new()
## `OrqwaCore.notices()`: `[{part, text}]`.
var _notices: Array = OrqwaCore.notices()


func _init() -> void:
	add_theme_constant_override("separation", 12)
	# The wordmark's bicycle is the mark, so it stands alone.
	var brand: TextureRect = TextureRect.new()
	brand.texture = WORDMARK
	brand.custom_minimum_size = Vector2(170, 40)
	brand.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	brand.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	brand.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	add_child(brand)
	var version_row: HBoxContainer = HBoxContainer.new()
	version_row.add_theme_constant_override("separation", 16)
	version_row.add_child(_version)
	_copy.focus_mode = Control.FOCUS_NONE
	_copy.pressed.connect(func() -> void: DisplayServer.clipboard_set(_version_report()))
	version_row.add_child(_copy)
	add_child(version_row)
	var updates: HFlowContainer = HFlowContainer.new()
	updates.add_theme_constant_override("h_separation", 16)
	_check_at_start.toggled.connect(
		func(on: bool) -> void:
			if _orqwa != null:
				_orqwa.set_checks_for_updates(on)
			_auto_update.disabled = not on
	)
	updates.add_child(_check_at_start)
	_auto_update.toggled.connect(
		func(on: bool) -> void:
			if _orqwa != null:
				_orqwa.set_updates_automatically(on)
	)
	updates.add_child(_auto_update)
	_check_now.focus_mode = Control.FOCUS_NONE
	_check_now.pressed.connect(_on_check_now)
	updates.add_child(_check_now)
	_update_status.add_theme_color_override("font_color", UiTheme.MUTED)
	updates.add_child(_update_status)
	add_child(updates)
	# Installed Velorbit is uninstalled here, as other apps are from their own settings (R343).
	_uninstall.focus_mode = Control.FOCUS_NONE
	_uninstall.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_uninstall.visible = DesktopInstall.can_uninstall()
	_uninstall.pressed.connect(_desktop.ask_uninstall)
	add_child(_uninstall)
	add_child(_desktop)
	_engine.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_engine.text = "Godot Engine %s" % Engine.get_version_info()["string"]
	_engine.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(_engine)
	# The link goes below the sentence where a language makes the two too wide for one line.
	var source: HFlowContainer = HFlowContainer.new()
	source.add_theme_constant_override("h_separation", 8)
	source.add_child(_free)
	var link: LinkButton = LinkButton.new()
	link.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	link.text = OrqwaCore.source_url()
	link.uri = link.text
	link.focus_mode = Control.FOCUS_NONE
	link.add_theme_color_override("font_color", UiTheme.ACCENT_TEXT)
	source.add_child(link)
	add_child(source)
	add_child(UiTheme.caption(tr("Licences")))
	var licences: HBoxContainer = HBoxContainer.new()
	licences.add_theme_constant_override("separation", 12)
	licences.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_parts.custom_minimum_size = Vector2(200, 0)
	_parts.focus_mode = Control.FOCUS_NONE
	_parts.item_selected.connect(_show_notice)
	licences.add_child(_parts)
	# Legal texts in their own words: not looked up for a translation, but selectable to copy.
	_notice.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_notice.editable = false
	_notice.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	_notice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_notice.add_theme_font_size_override("font_size", 13)
	licences.add_child(_notice)
	add_child(licences)
	_translate()
	_show_notice(0)


## Shows and changes this computer's update setting, and tells what a check found.
func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_check_at_start.set_pressed_no_signal(orqwa.checks_for_updates())
	_auto_update.set_pressed_no_signal(orqwa.updates_automatically())
	_auto_update.disabled = not orqwa.checks_for_updates()
	orqwa.update_ready.connect(
		func(version: String, _page: String, _on_quit: bool) -> void:
			_update_status.text = tr("velo^orbit %s is ready.") % version
	)
	orqwa.up_to_date.connect(func() -> void: _update_status.text = tr("velo^orbit is up to date."))
	orqwa.update_failed.connect(func(message: String) -> void: _update_status.text = message)
	orqwa.update_available.connect(
		func(version: String, _page: String, _installable: bool) -> void:
			_update_status.text = tr("velo^orbit %s is available.") % version
	)


func _on_check_now() -> void:
	if _orqwa != null and _orqwa.check_for_updates(true):
		_update_status.text = tr("Looking for updates…")


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_translate()


func _translate() -> void:
	var version: String = OrqwaCore.version()
	var commit: String = OrqwaCore.commit()
	var branch: String = OrqwaCore.branch()
	if commit.is_empty():
		_version.text = tr("Version %s") % version
	elif branch.is_empty():
		_version.text = tr("Version %s, commit %s") % [version, commit]
	else:
		_version.text = tr("Version %s, branch %s, commit %s") % [version, branch, commit]
	_copy.text = tr("Copy")
	_copy.tooltip_text = tr("Copy the version, e.g. for a bug report")
	_check_at_start.text = tr("Look for updates")
	_check_at_start.tooltip_text = tr(
		"When velo^orbit starts, then every few hours, never during a ride"
	)
	_auto_update.text = tr("Install updates automatically")
	_auto_update.tooltip_text = tr(
		"The new version is downloaded in the background and opens the next time you start velo^orbit"
	)
	_check_now.text = tr("Check for updates")
	_uninstall.text = tr("Uninstall velo^orbit…")
	_free.text = tr("velo^orbit is free software under the GNU General Public License, version 3:")
	var selected: PackedInt32Array = _parts.get_selected_items()
	_parts.clear()
	for notice: Dictionary in _notices:
		var part: String = notice["part"]
		_parts.add_item(_title(part))
	_parts.select(selected[0] if not selected.is_empty() else 0)


## The parts' titles, by the core's names for them; names stay as they are.
func _title(part: String) -> String:
	match part:
		"orqwa":
			return "velo^orbit"
		"godot":
			return "Godot Engine"
		"ffmpeg":
			return "FFmpeg"
		"crates":
			return tr("Rust libraries")
		"assets":
			return tr("Models and data")
	return part


func _show_notice(index: int) -> void:
	var notice: Dictionary = _notices[index]
	var text: String = notice["text"]
	_notice.text = text
	_notice.scroll_vertical = 0


## What the Copy button puts on the clipboard: ORQWA's version, branch and commit, Godot's and
## the system's, as a bug report asks for them.
func _version_report() -> String:
	var build: String = OrqwaCore.build()
	var orqwa: String = OrqwaCore.version() + ("" if build.is_empty() else " (%s)" % build)
	return (
		"velo^orbit %s, Godot %s, %s %s"
		% [orqwa, Engine.get_version_info()["string"], OS.get_name(), OS.get_version()]
	)
