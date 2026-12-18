"""Cliente LLM sobre BeeAI Framework + Ollama (Granite).

Se usa `ChatModel.run` directamente para textos largos (un artículo o un escrito judicial
dentro del argumento JSON de un `final_answer` rompe con facilidad en modelos de 8B) y la salida
estructurada (`response_format`) para las etapas de análisis. Los agentes con herramientas
(`RequirementAgent`) se reservan para tareas cortas; ver `agents.py`.
"""

from __future__ import annotations

import asyncio
import re
from collections.abc import Callable
from typing import Protocol, TypeVar

from pydantic import BaseModel

from backend.jull_agent.config import Settings

T = TypeVar("T", bound=BaseModel)

_THINK_RE = re.compile(r"<think>.*?</think>", re.DOTALL | re.IGNORECASE)
_THINK_OPEN_RE = re.compile(r"<think>.*\Z", re.DOTALL | re.IGNORECASE)

# Una sola inferencia local a la vez: en CPU/GPU doméstica, concurrencia = lentitud + OOM.
_SEMAPHORE = asyncio.Semaphore(1)


class LLMError(RuntimeError):
    """Error seguro de mostrar al usuario (sin trazas internas)."""


def strip_thinking(text: str) -> str:
    """Quita bloques <think>…</think> (Granite 4.2 razona por defecto) y bloques abiertos sin cierre."""
    text = _THINK_RE.sub("", text)
    text = _THINK_OPEN_RE.sub("", text)
    return text.strip()


class TextLLM(Protocol):
    """Interfaz mínima que consumen los modos; permite sustituir el modelo en pruebas."""

    model: str

    async def generate(
        self,
        system: str,
        user: str,
        *,
        temperature: float = 0.3,
        max_tokens: int = 3500,
        on_token: Callable[[str], None] | None = None,
    ) -> str: ...

    async def structured(self, system: str, user: str, schema: type[T], *, temperature: float = 0.1) -> T: ...


class GraniteLLM:
    """Granite servido por Ollama, orquestado con BeeAI."""

    def __init__(self, settings: Settings):
        self.settings = settings
        self.model = settings.model

    def _chat_model(self, temperature: float, max_tokens: int | None):
        try:
            from beeai_framework.adapters.ollama.backend.chat import OllamaChatModel
        except ImportError as exc:  # pragma: no cover - depende del entorno
            raise LLMError("Falta beeai-framework: ejecuta `pip install beeai-framework`.") from exc
        model = OllamaChatModel(model_id=self.model, base_url=self.settings.ollama_url)
        model.parameters.temperature = temperature
        if max_tokens:
            model.parameters.max_tokens = max_tokens
        return model

    async def generate(
        self,
        system: str,
        user: str,
        *,
        temperature: float = 0.3,
        max_tokens: int = 3500,
        on_token: Callable[[str], None] | None = None,
    ) -> str:
        from beeai_framework.backend import SystemMessage, UserMessage

        try:
            model = self._chat_model(temperature, max_tokens)
            messages = [SystemMessage(system), UserMessage(user)]
            chunks: list[str] = []

            async def _on_new_token(data, _event) -> None:
                piece = data.value.get_text_content()
                if piece:
                    chunks.append(piece)
                    if on_token:
                        on_token(piece)

            async with _SEMAPHORE:
                run = model.run(messages, stream=True).observe(lambda emitter: emitter.on("new_token", _on_new_token))
                response = await run
            text = response.get_text_content() or "".join(chunks)
        except LLMError:
            raise
        except Exception as exc:
            raise LLMError(
                f"No se pudo generar con {self.model} en {self.settings.ollama_url} "
                f"({type(exc).__name__}). ¿Está Ollama activo y el modelo descargado? "
                f"Prueba: ollama pull {self.model}"
            ) from exc
        text = strip_thinking(text)
        if not text:
            raise LLMError("El modelo devolvió una respuesta vacía.")
        return text

    async def structured(self, system: str, user: str, schema: type[T], *, temperature: float = 0.1) -> T:
        from beeai_framework.backend import SystemMessage, UserMessage

        try:
            model = self._chat_model(temperature, None)
            async with _SEMAPHORE:
                response = await model.run(
                    [SystemMessage(system), UserMessage(user)],
                    response_format=schema,
                )
            data = response.output_structured
        except Exception as exc:
            raise LLMError(f"Salida estructurada fallida con {self.model} ({type(exc).__name__}).") from exc
        if isinstance(data, schema):
            return data
        try:
            return schema.model_validate(data)
        except Exception as exc:
            raise LLMError("El modelo no devolvió el esquema esperado.") from exc
