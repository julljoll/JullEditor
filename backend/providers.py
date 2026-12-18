"""BeeAI adapter for local Ollama text generation."""

from __future__ import annotations

import asyncio
import ipaddress
import os
from dataclasses import dataclass
from typing import Any, Callable, Literal, Protocol
from urllib.parse import urlsplit

from backend.offline_mode import is_air_gapped

ProviderName = Literal["local"]
Message = dict[str, str]
_LOCAL_INFERENCE_SEMAPHORE = asyncio.Semaphore(1)


class ProviderError(RuntimeError):
    """Safe provider error suitable for returning to an API client."""


class ProviderConfigurationError(ProviderError):
    """A provider is missing required local configuration."""


@dataclass(frozen=True)
class ProviderResult:
    text: str
    provider: ProviderName
    model: str


class TextProvider(Protocol):
    provider: ProviderName
    model: str

    async def complete(
        self,
        messages: list[Message],
        system_instruction: str,
        temperature: float,
        max_tokens: int,
    ) -> ProviderResult: ...


def validate_local_endpoint(endpoint: str) -> str:
    clean_endpoint = endpoint.strip().rstrip("/")
    parsed = urlsplit(clean_endpoint)
    if (
        parsed.scheme not in {"http", "https"}
        or not parsed.hostname
        or parsed.username
        or parsed.password
        or parsed.query
        or parsed.fragment
    ):
        raise ProviderConfigurationError(
            "OLLAMA_BASE_URL debe ser una URL HTTP(S) sin credenciales, query ni fragmento."
        )
    if is_air_gapped():
        hostname = parsed.hostname.lower().rstrip(".")
        try:
            is_loopback = ipaddress.ip_address(hostname).is_loopback
        except ValueError:
            is_loopback = hostname == "localhost"
        if not is_loopback:
            raise ProviderConfigurationError(
                "En modo air-gapped, Ollama debe estar en localhost o una dirección loopback."
            )
    return clean_endpoint


@dataclass(frozen=True)
class OllamaProvider:
    endpoint: str
    model: str
    provider: Literal["local"] = "local"

    async def complete(
        self,
        messages: list[Message],
        system_instruction: str,
        temperature: float,
        max_tokens: int,
    ) -> ProviderResult:
        try:
            model_class, system_message, user_message, assistant_message = _load_beeai_ollama()
            model = model_class(model_id=self.model, base_url=self.endpoint)
            model.parameters.temperature = temperature
            model.parameters.max_tokens = max_tokens
            beeai_messages = [system_message(system_instruction)]
            for message in messages:
                role = message.get("role")
                content = message.get("content", "")
                if role == "user":
                    beeai_messages.append(user_message(content))
                elif role == "assistant":
                    beeai_messages.append(assistant_message(content))
                else:
                    raise ProviderError("BeeAI recibió un rol de mensaje no soportado.")
            async with _LOCAL_INFERENCE_SEMAPHORE:
                response = await model.run(beeai_messages)
            text = response.get_text_content().strip()
        except ProviderError:
            raise
        except Exception as exc:
            raise ProviderError(
                f"BeeAI/Ollama local no pudo completar la solicitud ({type(exc).__name__}: {exc})."
            ) from exc
        if not text:
            raise ProviderError("BeeAI/Ollama local no devolvió contenido de texto.")
        return ProviderResult(text, self.provider, self.model)

    async def stream(
        self,
        messages: list[Message],
        system_instruction: str,
        temperature: float,
        max_tokens: int,
        on_chunk: Callable[[str], None],
    ) -> ProviderResult:
        try:
            model_class, system_message, user_message, assistant_message = _load_beeai_ollama()
            model = model_class(model_id=self.model, base_url=self.endpoint)
            model.parameters.temperature = temperature
            model.parameters.max_tokens = max_tokens
            beeai_messages = [system_message(system_instruction)]
            for message in messages:
                role = message.get("role")
                content = message.get("content", "")
                if role == "user":
                    beeai_messages.append(user_message(content))
                elif role == "assistant":
                    beeai_messages.append(assistant_message(content))
                else:
                    raise ProviderError("BeeAI recibió un rol de mensaje no soportado.")

            chunks: list[str] = []

            async def on_new_token(data: Any, _event: Any) -> None:
                chunk = data.value.get_text_content()
                if chunk:
                    chunks.append(chunk)
                    on_chunk(chunk)

            async with _LOCAL_INFERENCE_SEMAPHORE:
                run = model.run(beeai_messages, stream=True).observe(
                    lambda emitter: emitter.on("new_token", on_new_token)
                )
                response = await run
            text = response.get_text_content().strip() or "".join(chunks).strip()
        except ProviderError:
            raise
        except Exception as exc:
            raise ProviderError(
                f"BeeAI/Ollama local no pudo completar la solicitud ({type(exc).__name__}: {exc})."
            ) from exc
        if not text:
            raise ProviderError("BeeAI/Ollama local no devolvió contenido de texto.")
        return ProviderResult(text, self.provider, self.model)


def _load_beeai_ollama():
    try:
        from beeai_framework.adapters.ollama.backend.chat import OllamaChatModel
        from beeai_framework.backend import AssistantMessage, SystemMessage, UserMessage
    except ImportError as exc:
        raise ProviderConfigurationError(
            "BeeAI Framework no está instalado. Instala las dependencias locales del proyecto."
        ) from exc
    return OllamaChatModel, SystemMessage, UserMessage, AssistantMessage


def get_provider(
    provider: str,
    local_endpoint: str | None = None,
    local_model: str | None = None,
) -> TextProvider:
    if provider != "local":
        raise ProviderConfigurationError("Solo se admite BeeAI Framework con Ollama local.")

    endpoint = local_endpoint or os.getenv("OLLAMA_BASE_URL", "").strip() or "http://localhost:11434"
    model = (
        (local_model or "").strip()
        or os.getenv("OLLAMA_MODEL", "").strip()
        or os.getenv("GRANITE_MODEL", "").strip()
        or "granite3.3:2b"
    )
    return OllamaProvider(
        endpoint=validate_local_endpoint(endpoint),
        model=model,
    )
