import React, { useEffect } from 'react';
import { Form, Input, InputNumber, Button, App as AntApp, Space } from 'antd';
import { FormatPainterOutlined } from '@ant-design/icons';
import type { Service } from '../types';
import { api } from '../api';

interface Props {
  service: Service;
  onSaved: (s: Service) => void;
}

interface FormValues {
  name: string;
  basePath: string;
  port?: number;
  description: string;
  defaultStatusCode: number;
  defaultResponse: string;
}

export default function ConfigPanel({ service, onSaved }: Props) {
  const { message } = AntApp.useApp();
  const [form] = Form.useForm<FormValues>();
  const [saving, setSaving] = React.useState(false);

  useEffect(() => {
    form.setFieldsValue({
      name: service.name,
      basePath: service.basePath,
      port: service.port ?? undefined,
      description: service.description,
      defaultStatusCode: service.defaultStatusCode,
      defaultResponse: service.defaultResponse || '{\n  "message": "ok"\n}'
    });
  }, [service, form]);

  const formatDefaultResponse = () => {
    const raw = form.getFieldValue('defaultResponse');
    try {
      const parsed = JSON.parse(raw);
      form.setFieldValue('defaultResponse', JSON.stringify(parsed, null, 2));
    } catch {
      message.error('不是合法的 JSON，无法格式化');
    }
  };

  const onFinish = async (values: FormValues) => {
    setSaving(true);
    try {
      const data = await api.update(service.id, {
        name: values.name,
        basePath: values.basePath,
        port: values.port ?? null,
        description: values.description,
        defaultStatusCode: values.defaultStatusCode,
        defaultResponse: values.defaultResponse
      });
      onSaved(data.service);
      message.success('配置已保存，接口已同步');
      if (data.warnings && data.warnings.length) {
        message.warning('配置已保存，但部分端口启动失败：' + data.warnings.join('；'));
      }
    } catch (e: any) {
      message.error('保存失败：' + e.message);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Form
      form={form}
      layout="vertical"
      style={{ maxWidth: 640 }}
      onFinish={onFinish}
    >
      <Form.Item
        label="服务名称"
        name="name"
        rules={[{ required: true, message: '请输入服务名称' }]}
      >
        <Input placeholder="如：用户服务" />
      </Form.Item>

      <Form.Item
        label="基础路径 basePath"
        name="basePath"
        extra="新增/修改后，该路径即作为可访问的 HTTP 接口挂载（不可为 /admin/api 开头）"
        rules={[{ required: true, message: '请输入基础路径' }]}
      >
        <Input placeholder="如：/api/users" />
      </Form.Item>

      <Form.Item
        label="自定义端口（可选）"
        name="port"
        extra="留空则使用主端口；填写后该服务将在独立端口 127.0.0.1:<端口> 提供 Mock 接口，与管理端口隔离（不可与后端管理端口相同）"
      >
        <InputNumber min={1} max={65535} style={{ width: '100%' }} placeholder="如：8080，留空表示主端口" />
      </Form.Item>

      <Form.Item label="描述" name="description">
        <Input placeholder="服务说明" />
      </Form.Item>

      <Form.Item label="默认状态码（未匹配规则时返回）" name="defaultStatusCode">
        <InputNumber min={100} max={599} style={{ width: 160 }} />
      </Form.Item>

      <Form.Item
        label={
          <span style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', width: '100%' }}>
            <span>默认响应体（未匹配规则时返回）</span>
            <Button type="link" size="small" icon={<FormatPainterOutlined />} onClick={formatDefaultResponse}>
              格式化 JSON
            </Button>
          </span>
        }
        name="defaultResponse"
      >
        <Input.TextArea rows={6} placeholder='{"message":"service online"}' />
      </Form.Item>

      <Form.Item>
        <Space>
          <Button type="primary" htmlType="submit" loading={saving}>
            保存配置
          </Button>
        </Space>
      </Form.Item>
    </Form>
  );
}
