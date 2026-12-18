"""JullAgent v5: agente editorial/forense/civil sobre BeeAI + OpenRAG + IBM Granite.

Principio de diseño (mitigación de alucinaciones jurídicas):
    las HERRAMIENTAS deterministas producen los hechos y las citas verificables,
    el LLM sólo redacta sobre ellos, y un VERIFICADOR rechaza lo que no se pueda trazar.
"""

__version__ = "5.0.0"
