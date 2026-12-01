#!/usr/bin/env python3
"""Exercise Linux X11 window creation/close, including actual .desktop launching."""
import argparse
import ctypes as C
import json
import os
from pathlib import Path
import subprocess
import time


def run(command, output, expected_prefix):
    x = C.CDLL('libX11.so.6')
    x.XOpenDisplay.argtypes=[C.c_char_p]; x.XOpenDisplay.restype=C.c_void_p
    x.XDefaultRootWindow.argtypes=[C.c_void_p]; x.XDefaultRootWindow.restype=C.c_ulong
    x.XQueryTree.argtypes=[C.c_void_p,C.c_ulong,C.POINTER(C.c_ulong),C.POINTER(C.c_ulong),C.POINTER(C.POINTER(C.c_ulong)),C.POINTER(C.c_uint)]
    x.XFetchName.argtypes=[C.c_void_p,C.c_ulong,C.POINTER(C.c_void_p)]
    x.XFree.argtypes=[C.c_void_p]
    x.XInternAtom.argtypes=[C.c_void_p,C.c_char_p,C.c_int]; x.XInternAtom.restype=C.c_ulong
    x.XSendEvent.argtypes=[C.c_void_p,C.c_ulong,C.c_int,C.c_long,C.c_void_p]
    x.XFlush.argtypes=[C.c_void_p]; x.XCloseDisplay.argtypes=[C.c_void_p]
    x.XGetWindowProperty.argtypes=[C.c_void_p,C.c_ulong,C.c_ulong,C.c_long,C.c_long,C.c_int,C.c_ulong,
                                  C.POINTER(C.c_ulong),C.POINTER(C.c_int),C.POINTER(C.c_ulong),C.POINTER(C.c_ulong),C.POINTER(C.c_void_p)]
    class XError(C.Structure):
        _fields_=[('type',C.c_int),('display',C.c_void_p),('resource',C.c_ulong),
                  ('serial',C.c_ulong),('error_code',C.c_ubyte),('request',C.c_ubyte),('minor',C.c_ubyte)]
    errors=[]
    @C.CFUNCTYPE(C.c_int,C.c_void_p,C.POINTER(XError))
    def handle_error(_display,event):
        # Windows can disappear between tree enumeration and property reads.
        if event.contents.error_code != 3:
            errors.append(event.contents.error_code)
        return 0
    x.XSetErrorHandler.argtypes=[C.c_void_p];x.XSetErrorHandler.restype=C.c_void_p
    previous_handler=x.XSetErrorHandler(C.cast(handle_error,C.c_void_p))
    display=x.XOpenDisplay(None)
    if not display:
        raise RuntimeError('an X11 display is required for the desktop launch check')
    root=x.XDefaultRootWindow(display)
    def property_value(window, name):
        actual=C.c_ulong(); kind=C.c_int(); count=C.c_ulong(); rest=C.c_ulong(); data=C.c_void_p()
        status=x.XGetWindowProperty(display,window,x.XInternAtom(display,name,0),0,2048,0,0,
                                    C.byref(actual),C.byref(kind),C.byref(count),C.byref(rest),C.byref(data))
        if status or not data.value: return []
        try:
            if kind.value == 32:
                values=C.cast(data,C.POINTER(C.c_ulong))
                return [values[i] for i in range(count.value)]
            return C.string_at(data,count.value)
        finally:
            x.XFree(data)
    def windows(window):
        rt=C.c_ulong(); parent=C.c_ulong(); children=C.POINTER(C.c_ulong)(); count=C.c_uint()
        if not x.XQueryTree(display,window,C.byref(rt),C.byref(parent),C.byref(children),C.byref(count)):
            return set()
        values=[children[i] for i in range(count.value)]
        if children: x.XFree(children)
        result=set()
        for child in values:
            name=C.c_void_p()
            if x.XFetchName(display,child,C.byref(name)) and name.value:
                title=C.string_at(name).decode(errors='replace'); x.XFree(name)
                if title=='RLC':
                    pid=property_value(child,b'_NET_WM_PID')
                    try:
                        executable=Path(f'/proc/{pid[0]}/cmdline').read_bytes().split(b'\0')[0].decode()
                        if Path(executable).is_relative_to(expected_prefix): result.add(child)
                    except (IndexError,OSError,UnicodeError):
                        pass
            result.update(windows(child))
        return result
    class Message(C.Structure):
        _fields_=[('type',C.c_int),('serial',C.c_ulong),('send_event',C.c_int),('display',C.c_void_p),('window',C.c_ulong),('message_type',C.c_ulong),('format',C.c_int),('data',C.c_long*5)]
    class Event(C.Union):
        _fields_=[('message',Message),('padding',C.c_long*24)]
    env=os.environ.copy()
    for key in ['WAYLAND_DISPLAY','WAYLAND_SOCKET','LD_LIBRARY_PATH']:
        env.pop(key,None)
    env['WINIT_UNIX_BACKEND']='x11'; env['RUST_LOG']='rlc=info'
    baseline=windows(root)
    output.parent.mkdir(parents=True,exist_ok=True)
    process=None
    try:
        with output.open('w') as log:
            process=subprocess.Popen(command,env=env,stdout=log,stderr=subprocess.STDOUT)
            deadline=time.monotonic()+20; found=set()
            while time.monotonic()<deadline:
                if process.poll() not in {None, 0}:
                    raise RuntimeError('desktop launcher failed: '+str(output))
                found=windows(root)-baseline
                if found: break
                time.sleep(.1)
            if not found: raise RuntimeError('desktop entry did not create an RLC window: '+str(output))
            time.sleep(1)
            icon=property_value(next(iter(found)),b'_NET_WM_ICON')
            identity=property_value(next(iter(found)),b'WM_CLASS')
            if icon[:2] != [32,32] or len(icon) < 1026:
                raise RuntimeError('RLC window icon property missing or invalid')
            if b'io.github.raman118.rlc' not in identity:
                raise RuntimeError('RLC window class does not match desktop integration')
            event=Event(); event.message.type=33; event.message.display=display
            event.message.window=next(iter(found)); event.message.format=32
            event.message.message_type=x.XInternAtom(display,b'WM_PROTOCOLS',0)
            event.message.data[0]=x.XInternAtom(display,b'WM_DELETE_WINDOW',0)
            x.XSendEvent(display,event.message.window,0,0,C.byref(event)); x.XFlush(display)
            deadline=time.monotonic()+10
            while time.monotonic()<deadline and found & windows(root): time.sleep(.1)
            if found & windows(root): raise RuntimeError('window remained after close request')
            code=process.wait(timeout=10)
            if code: raise RuntimeError(f'launch command returned {code}')
            if errors: raise RuntimeError(f'unexpected X11 errors: {errors}')
            return {'window_created':True,'window_closed':True,'launch_command_exit_code':code,
                    'window_icon_dimensions':icon[:2],'desktop_identity_verified':True,
                    'scope':'X11 launch/close; a detached desktop launcher status is not the player exit status; pixels not inspected'}
    finally:
        if process and process.poll() is None:
            process.kill(); process.wait()
        x.XCloseDisplay(display)
        x.XSetErrorHandler(previous_handler)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--desktop-entry',type=Path,required=True)
    parser.add_argument('--media',type=Path)
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args()
    command=['gio','launch',str(args.desktop_entry.resolve())]
    if args.media: command.append(str(args.media.resolve()))
    result=run(command,args.output,args.desktop_entry.resolve().parent.parent.parent)
    args.output.with_suffix('.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result))


if __name__=='__main__': main()
