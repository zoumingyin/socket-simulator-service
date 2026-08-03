import React, { useEffect, useState } from 'react';
import { Form, Input, Select, Button, Card, Tag, App as AntApp, Space, Typography } from 'antd';
import { ExperimentOutlined } from '@ant-design/icons';
import type { Service } from '../types';
import { serviceBase } from '../api';

interface Props {
  service: Service;
}

interface TestResult {
  status: number;
  statusText: string;
  time: number;
  body: string;
}

const METHODS = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH'];

export default function TestPanel({ service }: Props) {
  const { message } = AntApp.useApp();
  const [form] = Form.useForm<{ method: string; path: string; body: string }>();
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<TestResult | null>(null);
  const [apiBase, setApiBase] = useState('');
  useEffect(() => {
    serviceBase(service).then(setApiBase);
  }, [service]);

  const onFinish = async (values: { method: string; path: string; body: string }) => {
    let rel = values.path?.trim() || '/';
    if (!rel.startsWith('/')) rel = '/' + rel;
    const base = await serviceBase(service);
    const url = `${base}${service.basePath}${rel === '/' ? '' : rel}`;
    const method = values.method;
    const bodyRaw = values.body?.trim();

    setLoading(true);
    setResult(null);
    const t0 = performance.now();
    try {
      const opts: RequestInit = {
        method,
        headers: { 'Content-Type': 'application/json' }
      };
      if (bodyRaw && ['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) {
        opts.body = bodyRaw;
      }
      const res = await fetch(url, opts);
      const text = await res.text();
      const dt = performance.now() - t0;
      let pretty = text;
      try {
        pretty = JSON.stringify(JSON.parse(text), null, 2);
      } catch {
        /* 非 JSON 原样显示 */
      }
      setResult({ status: res.status, statusText: res.statusText, time: dt, body: pretty });
    } catch (e: any) {
      const dt = performance.now() - t0;
      setResult({ status: 0, statusText: 'ERROR', time: dt, body: '调用失败：' + e.message });
    } finally {
      setLoading(false);
    }
  };

  const statusColor =
    !result || result.status === 0
      ? 'red'
      : result.status < 300
      ? 'green'
      : result.status < 500
      ? 'orange'
      : 'red';

  return (
    <div style={{ maxWidth: 760 }}>
      <Form
        form={form}
        layout="vertical"
        initialValues={{ method: 'GET', path: '/', body: '' }}
        onFinish={onFinish}
      >
        <Space.Compact style={{ display: 'flex', marginBottom: 12 }}>
          <Form.Item name="method" noStyle>
            <Select
              style={{ width: 120 }}
              options={METHODS.map((m) => ({ label: m, value: m }))}
            />
          </Form.Item>
          <span
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              padding: '0 10px',
              background: '#f1f5f9',
              border: '1px solid #d9d9d9',
              borderLeft: 'none',
              fontFamily: 'monospace',
              fontSize: 13,
              color: '#64748b'
            }}
          >
            {service.basePath}
          </span>
          <Form.Item name="path" noStyle>
            <Input placeholder="/:id 等" style={{ flex: 1 }} />
          </Form.Item>
          <Button type="primary" htmlType="submit" loading={loading} icon={<ExperimentOutlined />}>
            发送
          </Button>
        </Space.Compact>

        <Form.Item label="请求体（JSON，POST/PUT/PATCH 有效）" name="body">
          <Input.TextArea rows={5} placeholder='{"name":"张三"}' />
        </Form.Item>
      </Form>

      {result && (
        <Card size="small" title="响应结果" style={{ marginTop: 8 }}>
          <Space style={{ marginBottom: 8 }}>
            <Tag color={statusColor}>
              {result.status === 0 ? 'ERROR' : `${result.status} ${result.statusText}`}
            </Tag>
            <Typography.Text type="secondary">{result.time.toFixed(0)} ms</Typography.Text>
            <Typography.Text type="secondary">请求地址：{apiBase}{service.basePath}</Typography.Text>
          </Space>
          <pre
            style={{
              margin: 0,
              background: '#0f172a',
              color: '#e2e8f0',
              padding: 14,
              borderRadius: 8,
              fontFamily: 'monospace',
              fontSize: 13,
              whiteSpace: 'pre-wrap',
              maxHeight: 420,
              overflow: 'auto'
            }}
          >
            {result.body}
          </pre>
        </Card>
      )}
    </div>
  );
}
