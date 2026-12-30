pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// First start: language, name and password of the administrator.
FocusScope {
    id: root

    required property Greeter controller
    property bool loginEdited: false
    property string problem: ""
    readonly property string shownProblem: problem || controller.setupError

    readonly property var latin: ({
        "а": "a", "б": "b", "в": "v", "г": "g", "д": "d", "е": "e", "ё": "e", "ж": "zh", "з": "z", "и": "i", "й": "y",
        "к": "k", "л": "l", "м": "m", "н": "n", "о": "o", "п": "p", "р": "r", "с": "s", "т": "t", "у": "u", "ф": "f",
        "х": "kh", "ц": "ts", "ч": "ch", "ш": "sh", "щ": "sch", "ъ": "", "ы": "y", "ь": "", "э": "e", "ю": "yu", "я": "ya"
    })

    // "Эльмар Назаров" gives "elmar".
    function suggest(name: string): string {
        const first = name.trim().toLowerCase().split(/\s+/)[0];
        return Array.from(first).map(c => root.latin[c] ?? c).join("").replace(/[^a-z0-9_-]/g, "").replace(/^[^a-z]+/, "").slice(0, 31);
    }

    // The service checks the same again.
    function check(): string {
        if (!/^[^:,]{1,64}$/.test(name.text.trim()))
            return "name";
        if (!/^[a-z][a-z0-9_-]{0,30}$/.test(login.text))
            return "login";
        if (password.text.length < 8)
            return "password";
        return password.text === repeat.text ? "" : "repeat";
    }

    function create(): void {
        root.problem = check();
        if (root.problem === "")
            root.controller.create(login.text, name.text.trim(), password.text);
    }

    component Line: Column {
        id: line
        property alias text: field.text
        property alias input: field.input
        property alias placeholder: field.placeholder
        property alias secret: field.secret
        property string title
        signal accepted

        width: parent.width
        spacing: 5
        VText {
            text: line.title
            font.weight: Font.Medium
        }
        Field {
            id: field
            width: parent.width
            enabled: !root.controller.busy
            onAccepted: line.accepted()
        }
    }

    GlassSurface {
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(20, (root.height - 70 - height) / 2)
        width: 440
        height: form.implicitHeight + 56

        Column {
            id: form
            anchors.fill: parent
            anchors.margins: 28
            spacing: 14

            VText {
                text: I18n.t("greeter.welcome")
                font.pixelSize: 24
                font.weight: Font.DemiBold
            }
            VText {
                width: parent.width
                wrapMode: Text.Wrap
                secondary: true
                text: I18n.t("greeter.account")
            }
            Segmented {
                width: parent.width
                options: [{ value: "en", text: "English" }, { value: "ru", text: "Русский" }]
                value: I18n.language
                label: I18n.t("greeter.language")
                onPicked: value => root.controller.setLanguage(value)
            }
            Line {
                id: name
                title: I18n.t("greeter.name")
                placeholder: I18n.t("greeter.name_hint")
                onTextChanged: if (!root.loginEdited) login.text = root.suggest(text)
                onAccepted: login.input.forceActiveFocus()
                Component.onCompleted: input.forceActiveFocus()
            }
            Line {
                id: login
                title: I18n.t("greeter.login")
                placeholder: I18n.t("greeter.login_hint")
                onAccepted: password.input.forceActiveFocus()
                Connections {
                    target: login.input
                    function onTextEdited(): void {
                        root.loginEdited = login.text !== "";
                    }
                }
            }
            Line {
                id: password
                title: I18n.t("greeter.password")
                placeholder: I18n.t("greeter.password_hint")
                secret: true
                onAccepted: repeat.input.forceActiveFocus()
            }
            Line {
                id: repeat
                title: I18n.t("greeter.repeat")
                placeholder: I18n.t("greeter.repeat_hint")
                secret: true
                onAccepted: root.create()
            }
            VText {
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                text: root.controller.busy ? I18n.t("greeter.creating") : root.shownProblem ? I18n.t("greeter.error_" + root.shownProblem) : ""
                color: root.controller.busy ? Tokens.text : Tokens.danger
                font.weight: Font.Medium
            }
            VButton {
                width: parent.width
                implicitHeight: 40
                kind: "primary"
                text: I18n.t("greeter.create")
                enabled: !root.controller.busy
                onClicked: root.create()
            }
        }
    }
}
