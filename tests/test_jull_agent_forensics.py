import hashlib
import shutil
import wave

import pytest
from PIL import Image

from backend.jull_agent.forensics import analyze, hash_file
from backend.jull_agent.forensics import report as rpt
from backend.jull_agent.forensics.whatsapp import parse_filename


def _jpeg_with_exif(path):
    img = Image.new("RGB", (4000, 3000), "gray")
    exif = Image.Exif()
    exif[0x010F], exif[0x0110] = "Acme", "Phone 9"  # Make, Model
    img.save(path, "JPEG", exif=exif)


def test_hashes_coinciden_con_hashlib(tmp_path):
    f = tmp_path / "a.bin"
    f.write_bytes(b"evidencia" * 1000)
    h = hash_file(f)
    assert h["sha256"] == hashlib.sha256(b"evidencia" * 1000).hexdigest()
    assert set(h) == {"sha256", "sha512", "md5"}


def test_fotografia_con_exif_es_compatible_con_camara_y_no_con_captura(tmp_path):
    f = tmp_path / "foto.jpg"
    _jpeg_with_exif(f)
    facts = analyze(f)
    assert facts["modalidad"] == "imagen_camara"
    assert facts["imagen"]["exif_seleccionado"]["fabricante"] == "Acme"
    assert facts["captura_de_pantalla"]["valoracion"] == "compatible con fotografía de cámara"


def test_captura_de_pantalla_por_indicios_multiples(tmp_path):
    f = tmp_path / "Screenshot_20240105-101010.png"
    Image.new("RGB", (1080, 2400), "white").save(f, "PNG")
    facts = analyze(f)
    assert facts["modalidad"] == "captura"
    assert len(facts["captura_de_pantalla"]["indicios_a_favor"]) >= 3
    assert "no sustituye" in facts["captura_de_pantalla"]["nota"]


def test_extension_que_no_coincide_con_la_firma_se_reporta(tmp_path):
    f = tmp_path / "falsa.jpg"
    Image.new("RGB", (10, 10)).save(f.with_suffix(".png"), "PNG")
    f.with_suffix(".png").rename(f)
    assert analyze(f)["extension_coincide_con_firma"] is False


def test_patron_de_nombre_whatsapp_se_marca_como_declarado():
    info = parse_filename(__import__("pathlib").Path("PTT-20240105-WA0003.opus"))
    assert info["coincide"] and info["tipo_declarado"] == "nota_de_voz" and info["fecha_en_nombre"] == "2024-01-05"
    assert "no verificado" in info["estatus"]
    assert not parse_filename(__import__("pathlib").Path("audio.opus"))["coincide"]


@pytest.mark.skipif(not shutil.which("ffprobe"), reason="ffprobe no disponible")
def test_audio_wav_via_ffprobe(tmp_path):
    f = tmp_path / "AUD-20240105-WA0001.wav"
    with wave.open(str(f), "wb") as w:
        w.setnchannels(1), w.setsampwidth(2), w.setframerate(16000)
        w.writeframes(b"\x00\x00" * 16000)
    facts = analyze(f)
    assert facts["modalidad"] == "whatsapp_audio"
    assert facts["audio"]["frecuencia_muestreo_hz"] == 16000 and round(facts["audio"]["duracion_s"]) == 1


def test_consistencia_detecta_hash_y_fecha_inventados(tmp_path):
    f = tmp_path / "foto.jpg"
    _jpeg_with_exif(f)
    facts = [analyze(f)]
    real = facts[0]["hash"]["sha256"]
    assert rpt.check_facts_consistency(f"El hash {real} coincide.", facts) == []
    bad = rpt.check_facts_consistency("Hash " + "a" * 64 + " tomado el 1999-01-01.", facts)
    assert len(bad) == 2


def test_hechos_son_deterministas_y_la_limitacion_whatsapp_aparece(tmp_path):
    f = tmp_path / "IMG-20240105-WA0012.jpg"
    _jpeg_with_exif(f)
    facts = [analyze(f)]
    assert facts[0]["modalidad"] == "whatsapp_imagen"
    assert facts[0]["hash"]["sha256"] in rpt.render_material(facts)
    assert "WhatsApp recomprime" in rpt.render_limitaciones(facts)
