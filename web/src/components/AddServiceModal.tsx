import React from 'react';
import { Modal, Form, Input, InputNumber, App as AntApp } from 'antd';
import type { Service } from '../types';
import { api } from '../api';

interface Props {
  open: boolean;
  onClose: () => void;
  onCreated: (s: Service) => void;
}

interface FormValues {
  name: string;
  basePath: string;
  port?: number;
  description: string;
}

export default function AddServiceModal({ open, onClose, onCreated }: Props) {
  const { message } = AntApp.useApp();
  const [form] = Form.useForm<FormValues>();
  const [saving, setSaving] = React.useState(false);

  const onOk = async () => {
    const values = await form.validateFields();
    setSaving(true);
    try {
      const data = await api.create({
        name: values.name,
        basePath: values.basePath,
        port: values.port ?? undefined,
        description: values.description,
        enabled: true
      });
      form.resetFields();
      onCreated(data.service);
      if (data.warnings && data.warnings.length) {
        message.warning('已创建，但部分端口启动失败：' + data.warnings.join('；'));
      }
    } catch (e: any) {
      message.error('创建失败：' + e.message);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      title="新增 HTTP 服务"
      open={open}
      onOk={onOk}
      onCancel={onClose}
      confirmLoading={saving}
      okText="创建并启用"
      cancelText="取消"
      destroyOnClose
    >
      <Form form={form} layout="vertical" style={{ marginTop: 12 }}>
        <Form.Item
          label="服务名称"
          name="name"
          rules={[{ required: true, message: '请输入服务名称' }]}
        >
          <Input placeholder="如：订单服务" />
        </Form.Item>
        <Form.Item
          label="基础路径 basePath"
          name="basePath"
          extra="保存后将自动创建该 HTTP 接口，立即可访问（不可为 /admin/api 开头）"
          rules={[{ required: true, message: '请输入基础路径' }]}
        >
          <Input placeholder="如：/api/orders" />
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
      </Form>
    </Modal>
  );
}
