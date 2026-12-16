"""Stand between room members and their room like a far-away connection would.

Forwards TCP from a local port to a room, holding everything for a delay with
some jitter, in order. Loss is a stall: TCP sends a lost segment again after a
few hundred milliseconds and everything behind it waits, so a lost chunk holds
up the stream. A cut drops every connection at once, as when a link goes down,
and members get back into their seats on their own.

    python tools/netem.py --listen 24880 --to 192.0.2.10:24873 --delay 50 --jitter 10 --loss 1 --cut-every 120

Members join the proxy's port instead of the room's. Delay and jitter are one
way, so a trip to the room and back takes about twice the delay.
"""
import argparse
import heapq
import random
import socket
import threading
import time

# how long TCP takes to send a lost segment again, about Windows' first retransmission timeout
RESEND = 0.3


def carry(source, target, delay, jitter, loss, closed):
    """Reads from source and writes to target, each chunk when its time comes, in the order read."""
    queue, ready = [], threading.Condition()
    last_due = [0.0]

    def write():
        while True:
            with ready:
                while not queue and not closed.is_set():
                    ready.wait(0.05)
                if closed.is_set() and not queue:
                    return
                due, _, chunk = queue[0]
                wait = due - time.monotonic()
                if wait > 0:
                    ready.wait(wait)
                    continue
                heapq.heappop(queue)
            if chunk is None:
                break
            try:
                target.sendall(chunk)
            except OSError:
                break
        closed.set()

    writer = threading.Thread(target=write, daemon=True)
    writer.start()
    count = 0
    while not closed.is_set():
        try:
            chunk = source.recv(65536)
        except OSError:
            chunk = b""
        due = time.monotonic() + (delay + random.uniform(-jitter, jitter)) / 1000
        if random.random() < loss / 100:
            due += RESEND
        # a stream keeps its order, a chunk never overtakes the one before it
        due = max(due, last_due[0])
        last_due[0] = due
        count += 1
        with ready:
            heapq.heappush(queue, (due, count, chunk or None))
            ready.notify()
        if not chunk:
            break
    writer.join()
    for end in (source, target):
        try:
            end.close()
        except OSError:
            pass


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--listen", type=int, required=True, help="the port members join")
    parser.add_argument("--to", required=True, help="the room, host:port")
    parser.add_argument("--delay", type=float, default=0, help="one-way delay in milliseconds")
    parser.add_argument("--jitter", type=float, default=0, help="up to this many milliseconds more or less, each way")
    parser.add_argument("--loss", type=float, default=0, help="percent of chunks that stall as if lost")
    parser.add_argument("--cut-every", type=float, default=0, help="drop every connection this often, in seconds")
    options = parser.parse_args()
    host, port = options.to.rsplit(":", 1)
    room = (host, int(port))

    links, lock = [], threading.Lock()
    listener = socket.create_server(("0.0.0.0", options.listen))

    def cut():
        while True:
            time.sleep(options.cut_every)
            with lock:
                dropping = list(links)
                links.clear()
            print(f"{time.strftime('%H:%M:%S')} cutting {len(dropping)} connection(s)", flush=True)
            for member, upstream, closed in dropping:
                closed.set()
                for end in (member, upstream):
                    try:
                        end.shutdown(socket.SHUT_RDWR)
                    except OSError:
                        pass

    if options.cut_every:
        threading.Thread(target=cut, daemon=True).start()
    print(f"members join port {options.listen}, the room is at {options.to}, "
          f"{options.delay} ms each way, jitter {options.jitter} ms, {options.loss}% stalls", flush=True)
    while True:
        member, address = listener.accept()
        try:
            upstream = socket.create_connection(room, timeout=5)
            upstream.settimeout(None)
        except OSError as error:
            print(f"could not reach the room, {error}", flush=True)
            member.close()
            continue
        for end in (member, upstream):
            end.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        closed = threading.Event()
        with lock:
            links.append((member, upstream, closed))
        print(f"{time.strftime('%H:%M:%S')} {address[0]}:{address[1]} connected", flush=True)
        for source, target in ((member, upstream), (upstream, member)):
            threading.Thread(target=carry, args=(source, target, options.delay, options.jitter, options.loss, closed), daemon=True).start()


if __name__ == "__main__":
    main()
