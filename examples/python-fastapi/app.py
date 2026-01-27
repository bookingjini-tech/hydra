"""
Example FastAPI app instrumented with OpenTelemetry.
Sends traces and logs to Hydra.
"""
import logging
import random
import time

from fastapi import FastAPI, HTTPException
from opentelemetry import trace
from opentelemetry.exporter.otlp.proto.grpc.trace_exporter import OTLPSpanExporter
from opentelemetry.exporter.otlp.proto.grpc._log_exporter import OTLPLogExporter
from opentelemetry.sdk.trace import TracerProvider
from opentelemetry.sdk.trace.export import BatchSpanProcessor
from opentelemetry.sdk.resources import Resource
from opentelemetry.sdk._logs import LoggerProvider, LoggingHandler
from opentelemetry.sdk._logs.export import BatchLogRecordProcessor
from opentelemetry.instrumentation.fastapi import FastAPIInstrumentor
from opentelemetry.instrumentation.logging import LoggingInstrumentor

# Configure resource
resource = Resource.create({"service.name": "demo-api"})

# Configure tracing
trace_provider = TracerProvider(resource=resource)
trace_provider.add_span_processor(
    BatchSpanProcessor(OTLPSpanExporter(endpoint="http://localhost:4317", insecure=True))
)
trace.set_tracer_provider(trace_provider)

# Configure logging
logger_provider = LoggerProvider(resource=resource)
logger_provider.add_log_record_processor(
    BatchLogRecordProcessor(OTLPLogExporter(endpoint="http://localhost:4317", insecure=True))
)
handler = LoggingHandler(logger_provider=logger_provider)
logging.getLogger().addHandler(handler)
logging.getLogger().setLevel(logging.INFO)

LoggingInstrumentor().instrument()

# Create app
app = FastAPI(title="Demo API")
FastAPIInstrumentor.instrument_app(app)

tracer = trace.get_tracer(__name__)
logger = logging.getLogger(__name__)


@app.get("/")
async def root():
    logger.info("Root endpoint called")
    return {"message": "Hello from demo-api"}


@app.get("/users/{user_id}")
async def get_user(user_id: int):
    logger.info(f"Fetching user {user_id}")
    
    with tracer.start_as_current_span("fetch_from_database") as span:
        # Simulate DB call
        time.sleep(random.uniform(0.01, 0.05))
        span.set_attribute("db.system", "postgresql")
        span.set_attribute("db.operation", "SELECT")
        
        if user_id == 0:
            logger.error("User not found")
            raise HTTPException(status_code=404, detail="User not found")
    
    return {"id": user_id, "name": f"User {user_id}"}


@app.get("/slow")
async def slow_endpoint():
    logger.warning("Slow endpoint called - this will take a while")
    
    with tracer.start_as_current_span("slow_operation"):
        time.sleep(random.uniform(0.5, 1.5))
    
    return {"status": "done"}


@app.get("/error")
async def error_endpoint():
    logger.error("Intentional error triggered")
    raise HTTPException(status_code=500, detail="Something went wrong")


@app.get("/chain")
async def chain_endpoint():
    """Simulates a chain of operations"""
    logger.info("Starting chain operation")
    
    with tracer.start_as_current_span("step_1_validate"):
        time.sleep(random.uniform(0.01, 0.02))
        logger.info("Validation complete")
    
    with tracer.start_as_current_span("step_2_process"):
        time.sleep(random.uniform(0.02, 0.05))
        logger.info("Processing complete")
    
    with tracer.start_as_current_span("step_3_save"):
        time.sleep(random.uniform(0.01, 0.03))
        logger.info("Save complete")
    
    return {"status": "chain complete"}


if __name__ == "__main__":
    import uvicorn
    uvicorn.run(app, host="0.0.0.0", port=8000)
