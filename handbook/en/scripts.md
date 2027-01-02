::: since 4.0.4071
Scripts and AI agents operate the running core through `paxon-core`: read the state, set up connections, exchange text and files, disconnect.
`paxon-core --mcp` speaks the Model Context Protocol (MCP) for AI agents, `paxon-core --api` JSON lines for scripts. Both have the same
functions and work over standard input and output, no port is opened.
:::

::: warning
Everything a script or agent sends goes out on the radio channels at once, without a question, under your callsign. You are responsible for
every transmission. Let an agent transmit only under supervision, and confirm its calls one by one if it offers that.
:::

## Requirements {#needs}

- A running core on the same computer, with a window or [without](page:without-window), or on [another computer](page:scripts#remote).
- `paxon-core` is beside the program: on Linux in the search path, on macOS in `/Applications/Paxon.app/Contents/MacOS`, on Windows in the
  program folder, for example `C:\Program Files\Paxon`.

## AI agent {#agent}

Enter Paxon at the agent as an MCP server of the type *stdio*, command `paxon-core`, argument `--mcp`. Many agents read a file of this form
for it:

```
{
  "mcpServers": {
    "paxon": {
      "command": "paxon-core",
      "args": ["--mcp"]
    }
  }
}
```

On macOS and Windows `command` needs the full path, on Windows with double backslashes. The agent then sees the
[functions](page:scripts#functions) as tools. A task reads for example: *Connect to DB0XYZ, read the list of the new messages and disconnect
again.*

A call waits 50 seconds at most; if an answer takes longer, the agent reads on. The core does not have to run before the first call.

## Script {#script}

`paxon-core --api` reads a JSON object per line and answers with a line. `do` names the function, `id` is up to you and comes back in the
answer:

```
{"id":1,"do":"connect","call":"DB0XYZ","port":"1"}
{"call":"DB0XYZ","channel":1,"id":1,"my_call":"DL1ABC","next":"212.0","ok":true,"state":"connected"}
{"id":2,"do":"send","channel":1,"text":"L 10","until":"=>","wait":120}
```

After an error `ok` is `false` and `error` names the reason. Several calls may run at a time; their answers then come in the order in which
they are ready. An example in Python:

```
import json, subprocess

paxon = subprocess.Popen(["paxon-core", "--api"], encoding="utf-8",
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def do(name, **args):
    print(json.dumps({"do": name, **args}), file=paxon.stdin, flush=True)
    answer = json.loads(paxon.stdout.readline())
    if not answer["ok"]:
        raise RuntimeError(answer["error"])
    return answer

c = do("connect", call="DB0XYZ")
do("read", channel=c["channel"], after=c["next"], until="=>", wait=60)
r = do("send", channel=c["channel"], text="L 10", until="=>", wait=120)
print("".join(b["text"] for b in r["text"] if b["kind"] == "received"))
do("disconnect", channel=c["channel"])
```

`{"do":"help"}` lists all functions with their parameters. After `{"do":"events","on":true}` lines with `event` come between the answers:
`connected`, `disconnected` and `text`, for incoming connections too. When the input ends, open calls are still answered. The exit code is 0,
1 if the core ends, 2 if none runs.

## Functions {#functions}

| Function | Effect | transmits |
|---|---|---|
| `status` | own callsigns, devices with radio channels and state, PaxNet | |
| `channels` | present connections with their channel | |
| `read` | text of a channel | |
| `monitor` | frames of the radio channels, filtered by callsigns (`calls`) and device (`port`); the last 2000 are available | |
| `heard` | stations heard | |
| `stations` | station database without passwords | |
| `paxnet` | neighbours, destinations and visitors of PaxNet | |
| `connect` | set up a connection; `call` also with digipeaters: `DL1ABC via DB0XYZ` | yes |
| `send` | send text, and read the answer at once if wanted | yes |
| `disconnect` | disconnect once all has been sent; at once with `now` | yes |
| `ping` | a `TEST` frame without a connection | yes |
| `send_file` | send a file, only with `--files` | yes |
| `received_file` | list and fetch received files, only with `--files` | |

`port` is a number or name from `status` and may be left out if only one device is ready. `my_call` has to be an own callsign from the
settings. The port `paxnet` leads to the node of this station, with the rights of the sysop. At most ten calls of `connect` and `ping` are
possible per minute.

Connections a script or agent has set up end with it. It can read, use and disconnect all others, those of a window too; the window shows what
it sends. Connects, pings and logins are in the file `paxon-core.log`.

## Reading text {#text}

`read` and `send` return the text in blocks: `received` from the other station, `sent` your own, `status` and `info` from Paxon. `next` is the
place behind it; given as `after`, the next call returns only what is new.

| Parameter | Meaning |
|---|---|
| `wait` | wait for text for so many seconds; without `wait` the answer comes at once |
| `until` | done as soon as this text has been received, such as the prompt |
| `quiet` | done when nothing more comes for so many seconds after text received; 5 without `until` |

`ended` names the reason for the end: `until`, `quiet`, `time`, `disconnected`, or `lines` if there is more text than asked for with `lines`.
On slow or busy radio channels `until` is more reliable than `quiet`.

## Files {#files}

`--files FOLDER` opens up a folder. `send_file` sends only files from this folder, with AutoBIN or the protocol named in `protocol`.
`received_file` lists received files and copies the one named in `name` into the folder; files that are there are not overwritten.

## Core on another computer {#remote}

1. [Let the computer in](page:manage-access), best with a name of its own for the script or agent, and save the access line
   `paxon://connect?…` in a file that only you can read.
2. Start `paxon-core --api --access FILE`, for an agent with `--mcp`.

The access can be revoked there on its own at any time.

## Security {#safety}

- Text received can contain instructions addressed to an agent. Paxon marks it as foreign; whether the agent follows them is up to the agent.
- An agent usually passes what it reads on to its provider, notes of the station database and frames overheard included.
- Settings, passwords and keys of Paxon are out of reach of the interface. PaxNet, however, can be changed at its prompt.

## Troubleshooting {#trouble}

`no core runs`
:   Start Paxon or the [service](page:server). On Linux only members of the group `paxon` reach the core of the system-wide service.

`which port?`
:   Several devices are ready. Give `port`.

`the text of the channel has started over`
:   The text of the channel has been cleared. Read without `after`.

The agent shows no tools
:   Check the path in `command`. `paxon-core --api` in the terminal shows whether the core can be reached.
