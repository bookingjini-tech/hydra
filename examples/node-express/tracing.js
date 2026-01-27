const { NodeSDK } = require('@opentelemetry/sdk-node');
const { getNodeAutoInstrumentations } = require('@opentelemetry/auto-instrumentations-node');
const { OTLPTraceExporter } = require('@opentelemetry/exporter-trace-otlp-grpc');
const { OTLPLogExporter } = require('@opentelemetry/exporter-logs-otlp-grpc');
const { Resource } = require('@opentelemetry/resources');
const { LoggerProvider, SimpleLogRecordProcessor } = require('@opentelemetry/sdk-logs');
const { logs } = require('@opentelemetry/api-logs');
const grpc = require('@grpc/grpc-js');

// Hydra ingestion key - get this from POST /api/keys
const HYDRA_INGEST_KEY = process.env.HYDRA_INGEST_KEY || '';

// Create metadata with auth header
const metadata = new grpc.Metadata();
metadata.set('authorization', `Bearer ${HYDRA_INGEST_KEY}`);

const resource = new Resource({
    'service.name': 'demo-node-api',
});

// Set up logging
const loggerProvider = new LoggerProvider({ resource });
loggerProvider.addLogRecordProcessor(
    new SimpleLogRecordProcessor(
        new OTLPLogExporter({
            url: 'http://localhost:4317',
            metadata,
        })
    )
);
logs.setGlobalLoggerProvider(loggerProvider);

// Set up tracing
const sdk = new NodeSDK({
    resource,
    traceExporter: new OTLPTraceExporter({
        url: 'http://localhost:4317',
        metadata,
    }),
    instrumentations: [
        getNodeAutoInstrumentations({
            '@opentelemetry/instrumentation-fs': { enabled: false },
        }),
    ],
});

sdk.start();

console.log('OpenTelemetry initialized with Hydra ingestion key');

process.on('SIGTERM', () => {
    sdk.shutdown()
        .then(() => loggerProvider.shutdown())
        .then(() => process.exit(0));
});
