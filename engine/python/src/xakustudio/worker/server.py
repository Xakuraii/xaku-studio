"""Persistent Python worker server handling JSON-RPC 2.0 requests."""

from __future__ import annotations

import json
import os
import platform
import sys
import threading
import time
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any, TextIO

from xakustudio.core.capabilities import probe_capabilities
from xakustudio.core.errors import CancelledError, ProviderUnavailableError, WorkerError
from xakustudio.core.model_registry import clear_cuda_cache, list_loaded_models, unload_models
from xakustudio.providers import build_default_registry
from xakustudio.worker.protocol import (
    INTERNAL_ERROR,
    INVALID_PARAMS,
    INVALID_REQUEST,
    METHOD_NOT_FOUND,
    PARSE_ERROR,
    PROTOCOL_VERSION,
    JsonRpcTransport,
    StderrLogger,
)


@dataclass
class TaskContext:
    """Execution context passed to worker task handlers."""

    task_id: str
    cancel_event: threading.Event
    emit_progress: Callable[[float, str, str], None]

    def check_cancelled(self) -> None:
        if self.cancel_event.is_set():
            raise CancelledError(self.task_id)


TaskHandler = Callable[[dict[str, Any], TaskContext], dict[str, Any]]


def _handle_self_test(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Deterministic diagnostic task to verify progress streaming and cancellation."""
    steps = max(1, min(int(payload.get("steps", 5)), 50))
    step_delay_ms = max(0, min(int(payload.get("step_delay_ms", 50)), 2000))

    for index in range(1, steps + 1):
        ctx.check_cancelled()
        percent = (index / steps) * 100.0
        ctx.emit_progress(percent, "self_test", f"Self-test step {index}/{steps}")
        if step_delay_ms > 0 and ctx.cancel_event.wait(step_delay_ms / 1000.0):
            raise CancelledError(ctx.task_id)

    return {
        "status": "passed",
        "steps_completed": steps,
        "python_version": platform.python_version(),
    }


def _lazy_stt(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.transcription.whisper_provider import handle_transcribe

    return handle_transcribe(payload, ctx)


def _lazy_diarize(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.diarization.pyannote_provider import handle_diarize

    return handle_diarize(payload, ctx)


def _lazy_voice_analyze(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.analysis import handle_voice_analyze

    return handle_voice_analyze(payload, ctx)


def _lazy_translate(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.translation.gemini_provider import handle_translate

    return handle_translate(payload, ctx)


def _lazy_tts_synthesize(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.router import handle_routed_tts_synthesize

    return handle_routed_tts_synthesize(payload, ctx)


def _lazy_tts_list_voices(_payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.router import list_all_tts_voices

    return {"voices": list_all_tts_voices()}


def _lazy_inspect_reference(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.reference_inspector import handle_inspect_reference

    return handle_inspect_reference(payload, ctx)


def _lazy_prepare_reference(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.reference_inspector import handle_prepare_reference

    return handle_prepare_reference(payload, ctx)


def _lazy_install_voxpocket(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.voxpocket_provider import install_voxpocket_model

    return install_voxpocket_model(payload, ctx)


def _lazy_voxpocket_status(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.voxpocket_provider import handle_voxpocket_status

    return handle_voxpocket_status(payload, ctx)


def _lazy_voxpocket_load(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.voxpocket_provider import handle_voxpocket_load

    return handle_voxpocket_load(payload, ctx)


def _lazy_voxpocket_remove(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.voxpocket_provider import remove_voxpocket_model

    return remove_voxpocket_model(payload, ctx)


def _lazy_audio_separate(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.separation.hdemucs_provider import handle_audio_separate

    return handle_audio_separate(payload, ctx)


def _lazy_emotion_analyze(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.emotion_provider import handle_emotion_analyze

    return handle_emotion_analyze(payload, ctx)


def _lazy_emotion_list_styles(_payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.emotion_provider import handle_emotion_list_styles

    return handle_emotion_list_styles()


def _lazy_install_local_nmt(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.translation.local_nmt_provider import handle_install_local_nmt

    return handle_install_local_nmt(payload, ctx)


def _lazy_local_nmt_status(_payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.translation.local_nmt_provider import local_nmt_status

    return local_nmt_status()


def _lazy_remove_local_nmt(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.translation.local_nmt_provider import handle_remove_local_nmt

    return handle_remove_local_nmt(payload, ctx)


def _lazy_ocr_detect_subtitles(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.ocr.rapidocr_provider import handle_ocr_detect_subtitles

    return handle_ocr_detect_subtitles(payload, ctx)


def _lazy_ocr_preview_mask(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.ocr.rapidocr_provider import handle_preview_mask

    return handle_preview_mask(payload, ctx)


def _lazy_detect_scenes(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.vision.scene_provider import handle_detect_scenes

    return handle_detect_scenes(payload, ctx)


def _lazy_cluster_visual_characters(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.vision.visual_character_provider import handle_cluster_visual_characters

    return handle_cluster_visual_characters(payload, ctx)


def _lazy_lipsync_check(_payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.lipsync.lipsync_provider import probe_lipsync_compatibility

    return probe_lipsync_compatibility()


def _lazy_lipsync_apply(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.lipsync.lipsync_provider import handle_lipsync_apply

    return handle_lipsync_apply(payload, ctx)


def _lazy_vc_convert(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    from xakustudio.voices.vc_provider import handle_vc_convert

    return handle_vc_convert(payload, ctx)


class WorkerServer:
    """Reads NDJSON JSON-RPC requests from stdin and dispatches handlers."""

    def __init__(
        self,
        in_stream: TextIO | None = None,
        out_stream: TextIO | None = None,
        err_stream: TextIO | None = None,
    ) -> None:
        self._in = in_stream or sys.stdin
        self._transport = JsonRpcTransport(out_stream)
        self._logger = StderrLogger(err_stream)
        self._registry = build_default_registry()
        self._started_at = time.monotonic()
        self._shutdown_event = threading.Event()
        self._tasks_lock = threading.Lock()
        self._active_tasks: dict[str, threading.Event] = {}
        self._task_threads: list[threading.Thread] = []
        self._loaded_models: set[str] = set()
        self._task_handlers: dict[str, TaskHandler] = {
            "system.self_test": _handle_self_test,
            "stt.transcribe": _lazy_stt,
            "diarization.run": _lazy_diarize,
            "voice.analyze": _lazy_voice_analyze,
            "translation.run": _lazy_translate,
            "tts.synthesize": _lazy_tts_synthesize,
            "tts.list_voices": _lazy_tts_list_voices,
            "voice.inspect_reference": _lazy_inspect_reference,
            "voice.prepare_reference": _lazy_prepare_reference,
            "model.install_voxpocket": _lazy_install_voxpocket,
            "model.voxpocket_status": _lazy_voxpocket_status,
            "model.voxpocket_load": _lazy_voxpocket_load,
            "model.voxpocket_remove": _lazy_voxpocket_remove,
            "model.install_local_nmt": _lazy_install_local_nmt,
            "model.local_nmt_status": _lazy_local_nmt_status,
            "model.remove_local_nmt": _lazy_remove_local_nmt,
            "emotion.analyze": _lazy_emotion_analyze,
            "emotion.list_styles": _lazy_emotion_list_styles,
            "ocr.detect_subtitles": _lazy_ocr_detect_subtitles,
            "ocr.preview_mask": _lazy_ocr_preview_mask,
            "vision.detect_scenes": _lazy_detect_scenes,
            "vision.cluster_characters": _lazy_cluster_visual_characters,
            "lipsync.check_compatibility": _lazy_lipsync_check,
            "lipsync.apply": _lazy_lipsync_apply,
            "vc.convert": _lazy_vc_convert,
            "audio.separate": _lazy_audio_separate,
        }

    def register_task_handler(self, task_type: str, handler: TaskHandler) -> None:
        self._task_handlers[task_type] = handler

    def run(self) -> int:
        self._logger.info(
            "worker_started",
            pid=os.getpid(),
            python_version=platform.python_version(),
            protocol_version=PROTOCOL_VERSION,
        )

        while not self._shutdown_event.is_set():
            raw_line = self._in.readline()
            if raw_line == "":
                # Parent closed stdin; shut down cleanly.
                break
            line = raw_line.strip()
            if not line:
                continue
            self._dispatch_line(line)

        self._cancel_all_active_tasks()
        self._join_task_threads(timeout=2.0)
        self._logger.info("worker_stopped", pid=os.getpid())
        return 0

    def _dispatch_line(self, line: str) -> None:
        try:
            msg = json.loads(line)
        except json.JSONDecodeError as exc:
            self._transport.send_error(None, PARSE_ERROR, f"Invalid JSON: {exc.msg}")
            return

        if not isinstance(msg, dict) or msg.get("jsonrpc") != "2.0":
            req_id = msg.get("id") if isinstance(msg, dict) else None
            self._transport.send_error(req_id, INVALID_REQUEST, "Invalid JSON-RPC 2.0 request")
            return

        req_id = msg.get("id")
        method = msg.get("method")
        params = msg.get("params") or {}

        if not isinstance(method, str) or not isinstance(params, dict):
            self._transport.send_error(req_id, INVALID_REQUEST, "Method must be string and params object")
            return

        if method == "system.handshake":
            self._handle_handshake(req_id, params)
        elif method == "system.health":
            self._handle_health(req_id)
        elif method == "system.capabilities":
            self._transport.send_result(
                req_id, probe_capabilities(self._registry.list_metadata())
            )
        elif method == "system.shutdown":
            self._shutdown_event.set()
            self._transport.send_result(req_id, {"shutting_down": True})
        elif method == "task.run":
            self._handle_task_run(req_id, params)
        elif method == "task.cancel":
            self._handle_task_cancel(req_id, params)
        elif method == "model.unload":
            self._handle_model_unload(req_id, params)
        else:
            self._transport.send_error(req_id, METHOD_NOT_FOUND, f"Unknown method '{method}'")

    def _handle_handshake(self, req_id: Any, params: dict[str, Any]) -> None:
        requested = str(params.get("protocol_version", PROTOCOL_VERSION))
        if requested.split(".")[0] != PROTOCOL_VERSION.split(".")[0]:
            self._transport.send_error(
                req_id,
                INVALID_PARAMS,
                f"Incompatible protocol version '{requested}'; worker supports '{PROTOCOL_VERSION}'",
            )
            return

        result = {
            "protocol_version": PROTOCOL_VERSION,
            "python_version": platform.python_version(),
            "pid": os.getpid(),
            "capabilities": probe_capabilities(self._registry.list_metadata()),
        }
        self._transport.send_result(req_id, result)

    def _handle_health(self, req_id: Any) -> None:
        with self._tasks_lock:
            active_ids = list(self._active_tasks.keys())
        self._transport.send_result(
            req_id,
            {
                "status": "ok",
                "pid": os.getpid(),
                "uptime_seconds": round(time.monotonic() - self._started_at, 3),
                "active_tasks": active_ids,
                "loaded_models": list_loaded_models(),
            },
        )

    def _handle_task_run(self, req_id: Any, params: dict[str, Any]) -> None:
        task_id = params.get("task_id")
        task_type = params.get("task_type")
        payload = params.get("payload") or {}

        if not isinstance(task_id, str) or not task_id:
            self._transport.send_error(req_id, INVALID_PARAMS, "'task_id' must be a non-empty string")
            return
        if not isinstance(task_type, str) or not task_type:
            self._transport.send_error(req_id, INVALID_PARAMS, "'task_type' must be a non-empty string")
            return
        if not isinstance(payload, dict):
            self._transport.send_error(req_id, INVALID_PARAMS, "'payload' must be an object")
            return

        handler = self._task_handlers.get(task_type)
        if handler is None:
            err = ProviderUnavailableError(
                task_type, f"No handler registered for task_type '{task_type}'"
            ).to_rpc_error()
            self._transport.send_error(req_id, err["code"], err["message"], err["data"])
            return

        cancel_event = threading.Event()
        with self._tasks_lock:
            if task_id in self._active_tasks:
                self._transport.send_error(
                    req_id, INVALID_PARAMS, f"Task '{task_id}' is already running"
                )
                return
            self._active_tasks[task_id] = cancel_event

        thread = threading.Thread(
            target=self._execute_task_thread,
            args=(req_id, task_id, task_type, payload, handler, cancel_event),
            daemon=True,
            name=f"xaku-task-{task_id[:8]}",
        )
        with self._tasks_lock:
            self._task_threads = [t for t in self._task_threads if t.is_alive()]
            self._task_threads.append(thread)
        thread.start()

    def _execute_task_thread(
        self,
        req_id: Any,
        task_id: str,
        task_type: str,
        payload: dict[str, Any],
        handler: TaskHandler,
        cancel_event: threading.Event,
    ) -> None:
        ctx = TaskContext(
            task_id=task_id,
            cancel_event=cancel_event,
            emit_progress=lambda pct, stage, msg: self._transport.emit_progress(
                task_id, pct, stage, msg
            ),
        )
        try:
            ctx.check_cancelled()
            result = handler(payload, ctx)
            self._transport.send_result(req_id, {"task_id": task_id, "output": result})
        except WorkerError as exc:
            rpc_err = exc.to_rpc_error()
            self._transport.send_error(req_id, rpc_err["code"], rpc_err["message"], rpc_err["data"])
        except Exception as exc:  # noqa: BLE001
            self._logger.error("task_execution_failed", task_id=task_id, task_type=task_type, error=str(exc))
            self._transport.send_error(
                req_id,
                INTERNAL_ERROR,
                f"Internal worker error: {exc}",
                {"error_type": "TaskExecutionError", "retryable": False, "task_id": task_id},
            )
        finally:
            with self._tasks_lock:
                self._active_tasks.pop(task_id, None)

    def _handle_task_cancel(self, req_id: Any, params: dict[str, Any]) -> None:
        task_id = params.get("task_id")
        if not isinstance(task_id, str) or not task_id:
            self._transport.send_error(req_id, INVALID_PARAMS, "'task_id' must be a non-empty string")
            return
        with self._tasks_lock:
            cancel_event = self._active_tasks.get(task_id)
        if cancel_event is None:
            self._transport.send_result(req_id, {"task_id": task_id, "cancelled": False, "found": False})
            return
        cancel_event.set()
        self._transport.send_result(req_id, {"task_id": task_id, "cancelled": True, "found": True})

    def _handle_model_unload(self, req_id: Any, params: dict[str, Any]) -> None:
        model_id = params.get("model_id")
        target = model_id if isinstance(model_id, str) and model_id.strip() else None
        if target is None:
            # Also invoke legacy unload_all hooks for safety
            from xakustudio.diarization.pyannote_provider import unload_all as unload_diar
            from xakustudio.separation.hdemucs_provider import unload_all as unload_sep
            from xakustudio.transcription.whisper_provider import unload_all as unload_stt
            from xakustudio.voices.voxpocket_provider import unload_all as unload_vp

            unload_stt()
            unload_diar()
            unload_sep()
            unload_vp()

        remaining = unload_models(target)
        cuda_cleared = clear_cuda_cache()
        self._transport.send_result(
            req_id,
            {"unloaded": True, "cuda_cache_cleared": cuda_cleared, "loaded_models": remaining},
        )

    def _cancel_all_active_tasks(self) -> None:
        with self._tasks_lock:
            for event in self._active_tasks.values():
                event.set()

    def _join_task_threads(self, timeout: float) -> None:
        with self._tasks_lock:
            threads = list(self._task_threads)
        deadline = time.monotonic() + timeout
        for thread in threads:
            remaining = max(0.0, deadline - time.monotonic())
            thread.join(timeout=remaining)
