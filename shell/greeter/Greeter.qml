import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import qs.services

// Signs in through greetd. When the computer has no user yet, asks the system
// service behind greetd-setup.sock to create the first one.
Scope {
    id: root

    property string mode: ""      // "" while loading, then "login" or "setup"
    property var users: []        // [{login, name}]
    property string login: ""
    property bool busy: false
    property string message: ""
    property bool failed: false
    // Something other than the password that PAM asks for, for example a new password.
    property string question: ""
    property bool questionSecret: true
    property string setupError: ""
    readonly property string userName: users.find(u => u.login === login)?.name ?? login

    property string answer: ""
    property var request: null
    signal cleared

    function setLanguage(code: string): void {
        Veyld.put("settings", "language", code);
    }

    function choose(login: string): void {
        root.login = login;
        const known = memory.data.languages?.[login];
        if (known === "ru" || known === "en")
            setLanguage(known);
    }

    function step(by: int): void {
        if (root.busy || root.users.length < 2)
            return;
        if (root.question !== "")
            Greetd.cancelSession();
        root.question = "";
        root.message = "";
        const i = root.users.findIndex(u => u.login === root.login);
        choose(root.users[(i + by + root.users.length) % root.users.length].login);
        root.cleared();
    }

    function submit(text: string): void {
        if (root.busy)
            return;
        root.message = "";
        root.busy = true;
        if (root.question !== "") {
            root.question = "";
            Greetd.respond(text);
        } else {
            root.answer = text;
            Greetd.createSession(root.login);
        }
    }

    function stop(message: string): void {
        root.answer = "";
        root.question = "";
        root.busy = false;
        root.failed = true;
        root.message = message;
        root.cleared();
    }

    // password goes to the service through its socket and is not kept here.
    function create(login: string, name: string, password: string): void {
        if (root.busy)
            return;
        root.busy = true;
        root.setupError = "";
        root.login = login;
        root.request = { language: I18n.language, login: login, name: name, password: password };
        service.connected = true;
    }

    function created(error: string): void {
        root.request = null;
        root.busy = false;
        root.setupError = error;
        if (error !== "")
            return;
        memory.remember();
        root.failed = false;
        root.message = I18n.t("greeter.created");
        userList.running = true;
    }

    Component.onCompleted: {
        if (!Greetd.available) {
            console.warn("there is no greetd");
            Qt.exit(1);
        }
    }

    Process {
        id: userList
        command: ["/usr/libexec/veyl/users"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.trim().split("\n");
                // Without the last line the list is not whole: let the text login take over.
                if (lines.pop() !== "end") {
                    console.warn("the list of users could not be read");
                    Qt.exit(1);
                    return;
                }
                root.users = lines.map(line => {
                    const parts = line.split("\t");
                    return { login: parts[0], name: parts[1] || parts[0] };
                });
                if (root.users.length > 0) {
                    const last = root.login || memory.data.user;
                    root.choose((root.users.find(u => u.login === last) ?? root.users[0]).login);
                }
                root.mode = root.users.length > 0 ? "login" : "setup";
            }
        }
    }

    Connections {
        target: Greetd
        function onAuthMessage(message: string, error: bool, responseRequired: bool, echoResponse: bool): void {
            if (!responseRequired) {
                root.failed = error;
                root.message = message;
            } else if (root.answer !== "" && !echoResponse) {
                const password = root.answer;
                root.answer = "";
                Greetd.respond(password);
            } else {
                root.question = message;
                root.questionSecret = !echoResponse;
                root.busy = false;
                root.cleared();
            }
        }
        function onAuthFailure(message: string): void {
            console.info("greetd refused the login:", message);
            root.stop(I18n.t(message.includes("MAXTRIES") ? "lock.tries" : message.includes("AUTH_ERR") || message.includes("USER_UNKNOWN") ? "lock.wrong" : "greeter.refused"));
        }
        function onError(error: string): void {
            // greetd also complains about the cancelling of a login it has just refused.
            if (root.busy)
                root.stop(I18n.t("greeter.error"));
        }
        function onReadyToLaunch(): void {
            memory.remember();
            Greetd.launch(["/usr/libexec/veyl/session"], ["LANG=" + (I18n.language === "ru" ? "ru_RU" : "en_US") + ".UTF-8"], true);
        }
    }

    Socket {
        id: service
        path: "/run/greetd-setup.sock"
        parser: SplitParser {
            onRead: line => {
                const reply = JSON.parse(line);
                root.created(reply.ok === true ? "" : reply.error);
            }
        }
        onConnectedChanged: {
            if (connected) {
                write(JSON.stringify(root.request) + "\n");
                flush();
                root.request = Object.assign({}, root.request, { password: "" });
            } else if (root.request !== null) {
                root.created("failed");
            }
        }
        onError: if (root.request !== null) root.created("failed")
    }

    // The last user, and the language each user has chosen.
    FileView {
        id: memory
        property var data: {
            try {
                return JSON.parse(text()) ?? {};
            } catch (e) {
                return {};
            }
        }
        function remember(): void {
            data = { user: root.login, languages: Object.assign({}, data.languages, { [root.login]: I18n.language }) };
            setText(JSON.stringify(data));
        }
        path: (Quickshell.env("HOME") ?? "") + "/veyl-greeter.json"
        blockLoading: true
        blockWrites: true
        printErrors: false
    }
}
