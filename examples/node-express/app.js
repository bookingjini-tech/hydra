require('./tracing');

const express = require('express');
const { trace, context } = require('@opentelemetry/api');
const { logs } = require('@opentelemetry/api-logs');

const app = express();
const tracer = trace.getTracer('demo-node-api');
const logger = logs.getLogger('demo-node-api');

// Helper to log with trace context
function log(severity, message, attrs = {}) {
    const span = trace.getActiveSpan();
    const spanContext = span?.spanContext();
    
    logger.emit({
        severityNumber: severity,
        severityText: getSeverityText(severity),
        body: message,
        attributes: attrs,
        ...(spanContext && {
            traceId: spanContext.traceId,
            spanId: spanContext.spanId,
        }),
    });
    
    console.log(`[${getSeverityText(severity)}] ${message}`);
}

function getSeverityText(num) {
    if (num <= 4) return 'TRACE';
    if (num <= 8) return 'DEBUG';
    if (num <= 12) return 'INFO';
    if (num <= 16) return 'WARN';
    if (num <= 20) return 'ERROR';
    return 'FATAL';
}

app.get('/', (req, res) => {
    log(9, 'Root endpoint called');
    res.json({ message: 'Hello from demo-node-api' });
});

app.get('/users/:id', (req, res) => {
    log(9, `Fetching user ${req.params.id}`);
    
    const span = tracer.startSpan('fetch_user_from_db');
    span.setAttribute('db.system', 'mongodb');
    span.setAttribute('user.id', req.params.id);
    
    // Simulate DB call
    setTimeout(() => {
        if (req.params.id === '0') {
            log(17, 'User not found', { user_id: req.params.id });
            span.setStatus({ code: 2, message: 'Not found' });
            span.end();
            res.status(404).json({ error: 'User not found' });
        } else {
            log(9, `Found user ${req.params.id}`);
            span.end();
            res.json({ id: req.params.id, name: `User ${req.params.id}` });
        }
    }, Math.random() * 50);
});

app.get('/slow', (req, res) => {
    log(13, 'Slow endpoint called - this will take a while');
    
    const span = tracer.startSpan('slow_operation');
    
    setTimeout(() => {
        log(9, 'Slow operation completed');
        span.end();
        res.json({ status: 'done' });
    }, 500 + Math.random() * 1000);
});

app.get('/error', (req, res) => {
    log(17, 'Intentional error triggered');
    
    const span = tracer.startSpan('error_operation');
    span.recordException(new Error('Intentional error'));
    span.setStatus({ code: 2, message: 'Error' });
    span.end();
    
    res.status(500).json({ error: 'Something went wrong' });
});

app.get('/chain', (req, res) => {
    log(9, 'Starting chain operation');
    
    const span1 = tracer.startSpan('step_1_validate');
    setTimeout(() => {
        log(9, 'Validation complete');
        span1.end();
        
        const span2 = tracer.startSpan('step_2_process');
        setTimeout(() => {
            log(9, 'Processing complete');
            span2.end();
            
            const span3 = tracer.startSpan('step_3_save');
            setTimeout(() => {
                log(9, 'Save complete');
                span3.end();
                res.json({ status: 'chain complete' });
            }, 10 + Math.random() * 30);
        }, 20 + Math.random() * 50);
    }, 10 + Math.random() * 20);
});

const PORT = 3000;

// Auto-generate traffic on startup
app.listen(PORT, () => {
    console.log(`Demo Node API running on http://localhost:${PORT}`);
    console.log('Auto-generating traffic to Hydra...\n');
    
    // Generate initial traffic
    generateTraffic();
    
    // Keep generating traffic every 3 seconds
    setInterval(generateTraffic, 3000);
});

async function generateTraffic() {
    const endpoints = [
        'http://localhost:3000/',
        'http://localhost:3000/users/1',
        'http://localhost:3000/users/42',
        'http://localhost:3000/users/0',  // 404
        'http://localhost:3000/chain',
        'http://localhost:3000/slow',
        'http://localhost:3000/error',    // 500
    ];
    
    // Pick 2-3 random endpoints
    const count = 2 + Math.floor(Math.random() * 2);
    for (let i = 0; i < count; i++) {
        const url = endpoints[Math.floor(Math.random() * endpoints.length)];
        try {
            await fetch(url);
        } catch (e) {
            // ignore
        }
    }
}
