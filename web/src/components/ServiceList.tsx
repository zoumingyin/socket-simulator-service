import React from 'react';
import { Tag, Button, Popconfirm, Empty, Space, Typography } from 'antd';
import { ExperimentOutlined, DeleteOutlined, ExportOutlined } from '@ant-design/icons';
import type { Service } from '../types';
import { serviceBase } from '../api';

interface Props {
  services: Service[];
  currentId?: string;
  onSelect: (s: Service) => void;
  onTest: (s: Service) => void;
  onDelete: (s: Service) => void;
}

const { Text } = Typography;

export default function ServiceList({ services, currentId, onSelect, onTest, onDelete }: Props) {
  if (!services.length) {
    return <Empty description="暂无服务" style={{ marginTop: 40 }} />;
  }
  return (
    <div style={{ padding: '8px 12px' }}>
      {services.map((s) => (
        <div
          key={s.id}
          onClick={() => onSelect(s)}
          style={{
            cursor: 'pointer',
            padding: '12px 16px',
            borderRadius: 8,
            marginBottom: 10,
            border: '1px solid #e3e8ef',
            background: s.id === currentId ? '#eff6ff' : '#fff',
            borderColor: s.id === currentId ? '#2563eb' : '#e3e8ef',
            transition: 'all 0.2s',
          }}
        >
          {/* 第一行：服务名 + 状态标签 */}
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 6 }}>
            <Text strong style={{ fontSize: 15, flexShrink: 0 }}>{s.name}</Text>
            <Space size={4} style={{ flexShrink: 0 }}>
              <Tag color={s.enabled ? 'green' : 'default'} style={{ marginInlineEnd: 0 }}>
                {s.enabled ? '启用' : '停用'}
              </Tag>
              {s.port ? (
                <Tag color="blue" style={{ marginInlineEnd: 0 }}>端口 {s.port}</Tag>
              ) : (
                <Tag style={{ marginInlineEnd: 0 }}>主端口</Tag>
              )}
              <Tag style={{ marginInlineEnd: 0 }}>{s.rules?.length || 0} 条规则</Tag>
            </Space>
          </div>

          {/* 第二行：路径 */}
          <Text type="secondary" style={{ fontFamily: 'monospace', fontSize: 12, display: 'block', marginBottom: 10 }}>
            {s.basePath}
          </Text>

          {/* 第三行：操作按钮 */}
          <Space size={8}>
            <Button
              size="small"
              icon={<ExportOutlined />}
              onClick={(e) => {
                e.stopPropagation();
                serviceBase(s).then((base) =>
                  window.open(`${base}${s.basePath}`, '_blank')
                );
              }}
            >
              访问
            </Button>
            <Button
              size="small"
              icon={<ExperimentOutlined />}
              onClick={(e) => {
                e.stopPropagation();
                onTest(s);
              }}
            >
              测试
            </Button>
            <Popconfirm
              title="确认删除？"
              okText="删除"
              okButtonProps={{ danger: true }}
              cancelText="取消"
              onConfirm={(e) => {
                e?.stopPropagation();
                onDelete(s);
              }}
              onCancel={(e) => e?.stopPropagation()}
            >
              <Button size="small" danger icon={<DeleteOutlined />} onClick={(e) => e.stopPropagation()}>
                删除
              </Button>
            </Popconfirm>
          </Space>
        </div>
      ))}
    </div>
  );
}
