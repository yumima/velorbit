class_name DesktopInstall
extends Node
## Installing Velorbit into the desktop and uninstalling it (R343). The core does the work;
## this asks the rider. On Linux, Velorbit started from its downloaded AppImage offers to
## install itself, then starts again from the installed copy. Uninstalling, from Settings →
## About, asks whether the rider's rides, courses and settings go too.

var _offer: ConfirmationDialog = ConfirmationDialog.new()
var _uninstall: ConfirmationDialog = ConfirmationDialog.new()
var _remove_data: CheckBox = CheckBox.new()
var _problem: AcceptDialog = AcceptDialog.new()


## Runs `--install` or `--uninstall [--remove-data]` given after `--` on the command line (the
## one-line installer and the AppRun pass them so), printing the answer as JSON, then a sentence
## for the rider. The exit code to quit with: 0 done, 1 failed; -1 when there was no command.
static func run_command_line() -> int:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	if args.has("--install"):
		var answer: Dictionary = OrqwaCore.install_into_desktop()
		print(JSON.stringify(answer))
		if not answer["ok"]:
			printerr(
				(
					TranslationServer.translate("velo^orbit could not install itself: %s")
					% answer["error"]
				)
			)
			return 1
		print(
			TranslationServer.translate(
				"velo^orbit is installed: open it from your applications menu."
			)
		)
		return 0
	if args.has("--uninstall"):
		var remove_data: bool = args.has("--remove-data")
		var error: String = OrqwaCore.uninstall(remove_data, OS.get_user_data_dir())
		print(JSON.stringify({"ok": error.is_empty(), "error": error}))
		if not error.is_empty():
			printerr(TranslationServer.translate("velo^orbit could not be uninstalled: %s") % error)
			return 1
		if remove_data:
			print(
				TranslationServer.translate(
					"velo^orbit is uninstalled, and your rides, courses and settings are deleted."
				)
			)
		else:
			print(
				TranslationServer.translate(
					"velo^orbit is uninstalled. Your rides, courses and settings are kept."
				)
			)
		return 0
	return -1


## Whether this Velorbit was installed, and so can be uninstalled from Settings → About.
static func can_uninstall() -> bool:
	return OrqwaCore.desktop_state() == "installed"


func _init() -> void:
	for dialog: AcceptDialog in [_offer, _uninstall, _problem]:
		dialog.theme = UiTheme.build()
		dialog.exclusive = true
		add_child(dialog)
	_offer.confirmed.connect(_install)
	_uninstall.confirmed.connect(_on_uninstall_confirmed)
	var body: VBoxContainer = VBoxContainer.new()
	body.add_theme_constant_override("separation", 12)
	var text: Label = Label.new()
	text.name = "Text"
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size = Vector2(420, 0)
	body.add_child(text)
	body.add_child(_remove_data)
	_uninstall.add_child(body)
	_translate()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_translate()


func _translate() -> void:
	_offer.title = tr("Install velo^orbit")
	_offer.dialog_text = (
		tr("Install velo^orbit on this computer?")
		+ "\n\n"
		+ tr("It is added to your applications menu and dock, and keeps itself up to date.")
	)
	_offer.ok_button_text = tr("Install")
	_offer.cancel_button_text = tr("Not now")
	_uninstall.title = tr("Uninstall velo^orbit")
	var text: Label = _uninstall.find_child("Text", true, false)
	text.text = tr("velo^orbit is removed from this computer and quits.")
	_remove_data.text = tr("Also delete my rides, courses and settings")
	_uninstall.ok_button_text = tr("Uninstall")
	_uninstall.cancel_button_text = tr("Cancel")
	_problem.title = tr("velo^orbit")


## Offers to install Velorbit when it runs from its downloaded AppImage.
func offer_if_installable() -> void:
	if OrqwaCore.desktop_state() == "installable":
		_offer.popup_centered()


## Asks before uninstalling, the rider's data kept unless they tick otherwise.
func ask_uninstall() -> void:
	_remove_data.button_pressed = false
	_uninstall.popup_centered()


## Installs, then starts the installed Velorbit and quits this one, so updates and the menu
## entry use the same copy.
func _install() -> void:
	var answer: Dictionary = OrqwaCore.install_into_desktop()
	if not answer["ok"]:
		_tell(tr("velo^orbit could not install itself: %s") % answer["error"])
		return
	var installed: String = answer["path"]
	OS.create_process(installed, PackedStringArray())
	get_tree().quit()


func _on_uninstall_confirmed() -> void:
	var error: String = OrqwaCore.uninstall(_remove_data.button_pressed, OS.get_user_data_dir())
	if not error.is_empty():
		_tell(tr("velo^orbit could not be uninstalled: %s") % error)
		return
	get_tree().quit()


func _tell(text: String) -> void:
	_problem.dialog_text = text
	_problem.popup_centered()
