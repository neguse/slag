target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%globalParams = type { [2 x i32] }
%dx.types.NodeRecordHandle = type { i8* }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], i32 }
%struct.Record_0 = type { [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%dx.types.NodeRecordInfo = type { i32, i32 }
%dx.types.NodeHandle = type { i8* }
%dx.types.NodeInfo = type { i32, i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@results = external constant %dx.types.Handle, align 4
@globalParams = external constant %dx.types.Handle, align 4

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32, %dx.types.NodeRecordHandle, %dx.types.NodeRecordInfo) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32, %dx.types.NodeHandle, %dx.types.NodeInfo) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32, %dx.types.Handle) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind readnone
declare %struct.Record_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Record_0(i32, %dx.types.NodeRecordHandle, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

; Function Attrs: nounwind
declare %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32, %dx.types.NodeHandle, i32, i1) #2

; Function Attrs: nounwind
declare void @dx.op.outputComplete(i32, %dx.types.NodeRecordHandle) #2

define void @takes() {
  %1 = load %dx.types.Handle, %dx.types.Handle* @results, align 4
  %2 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %1)  ; CreateHandleForLib(Resource)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %4 = load %dx.types.Handle, %dx.types.Handle* @globalParams, align 4
  %5 = call %dx.types.Handle @dx.op.createHandleForLib.dx.types.Handle(i32 160, %dx.types.Handle %4)  ; CreateHandleForLib(Resource)
  %6 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %5, %dx.types.ResourceProperties { i32 13, i32 8 })  ; AnnotateHandle(res,props)
  %7 = alloca [12 x float], align 4
  %8 = alloca [12 x float], align 4
  %9 = call %dx.types.NodeRecordHandle @dx.op.createNodeInputRecordHandle(i32 250, i32 0)  ; CreateNodeInputRecordHandle(MetadataIdx)
  %10 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %9, %dx.types.NodeRecordInfo { i32 97, i32 196 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %11 = call %dx.types.NodeHandle @dx.op.createNodeOutputHandle(i32 247, i32 0)  ; CreateNodeOutputHandle(MetadataIdx)
  %12 = call %dx.types.NodeHandle @dx.op.annotateNodeHandle(i32 249, %dx.types.NodeHandle %11, %dx.types.NodeInfo { i32 6, i32 196 })  ; AnnotateNodeHandle(node,props)
  %13 = call %struct.Record_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Record_0(i32 239, %dx.types.NodeRecordHandle %10, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %14 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %6, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %15 = extractvalue %dx.types.CBufRet.i32 %14, 0
  %16 = extractvalue %dx.types.CBufRet.i32 %14, 1
  %17 = mul i32 %15, 3
  %18 = add i32 %17, %16
  %19 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 %18
  %20 = load float, float addrspace(6)* %19, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 0, i32 0, float %20, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %21 = add i32 %17, 1
  %22 = add i32 %17, 2
  %23 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %16, i32 %21
  %24 = load float, float addrspace(6)* %23, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 1, i32 0, float %24, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %25 = add i32 4, %15
  %26 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 %16, i32 %25
  %27 = load float, float addrspace(6)* %26, align 4
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 2, i32 0, float %27, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %28 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 %17
  %29 = load float, float addrspace(6)* %28, align 4
  %30 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 %21
  %31 = load float, float addrspace(6)* %30, align 4
  %32 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 %22
  %33 = load float, float addrspace(6)* %32, align 4
  %34 = icmp eq i32 %16, 1
  %35 = select i1 %34, float %31, float %33
  %36 = icmp eq i32 %16, 0
  %37 = select i1 %36, float %29, float %35
  %38 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 1
  %39 = load float, float addrspace(6)* %38, align 4
  %40 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 3
  %41 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 5
  %42 = fadd fast float %37, %39
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 3, i32 0, float %42, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %43 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 0
  %44 = load float, float addrspace(6)* %43, align 4
  %45 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 2
  %46 = load float, float addrspace(6)* %45, align 4
  %47 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 4
  %48 = load float, float addrspace(6)* %47, align 4
  %49 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 1
  %50 = load float, float addrspace(6)* %49, align 4
  %51 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 3
  %52 = load float, float addrspace(6)* %51, align 4
  %53 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 0, i32 5
  %54 = load float, float addrspace(6)* %53, align 4
  %55 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 0
  %56 = load float, float addrspace(6)* %55, align 4
  %57 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 2
  %58 = load float, float addrspace(6)* %57, align 4
  %59 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 4
  %60 = load float, float addrspace(6)* %59, align 4
  %61 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 1
  %62 = load float, float addrspace(6)* %61, align 4
  %63 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 3
  %64 = load float, float addrspace(6)* %63, align 4
  %65 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 2, i32 1, i32 5
  %66 = load float, float addrspace(6)* %65, align 4
  %67 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %15, i32 0
  %68 = load float, float addrspace(6)* %67, align 4
  %69 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %15, i32 2
  %70 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %15, i32 3
  %71 = load float, float addrspace(6)* %70, align 4
  %72 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %15, i32 5
  %73 = select i1 %36, float %68, float %71
  %74 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %16, i32 1
  %75 = load float, float addrspace(6)* %74, align 4
  %76 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 %16, i32 4
  %77 = load float, float addrspace(6)* %76, align 4
  %78 = icmp eq i32 %15, 0
  %79 = select i1 %78, float %75, float %77
  %80 = fmul fast float 1.000000e+01, %79
  %81 = fadd fast float %73, %80
  %82 = load float, float addrspace(6)* %69, align 4
  %83 = load float, float addrspace(6)* %72, align 4
  %84 = select i1 %78, float %82, float %83
  %85 = fmul fast float 1.000000e+02, %84
  %86 = fadd fast float %81, %85
  %87 = select i1 %78, float %44, float %56
  %88 = select i1 %78, float %48, float %60
  %89 = select i1 %78, float %50, float %62
  %90 = select i1 %78, float %54, float %66
  %91 = select i1 %36, float %87, float %89
  %92 = select i1 %36, float %46, float %58
  %93 = select i1 %36, float %52, float %64
  %94 = select i1 %78, float %92, float %93
  %95 = fmul fast float 1.000000e+01, %94
  %96 = fadd fast float %91, %95
  %97 = select i1 %78, float %88, float %90
  %98 = fmul fast float 1.000000e+02, %97
  %99 = fadd fast float %96, %98
  %100 = fadd fast float %86, %99
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 4, i32 0, float %100, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %101 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 0
  %102 = load float, float addrspace(6)* %101, align 4
  %103 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 1
  %104 = load float, float addrspace(6)* %103, align 4
  %105 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 2
  %106 = load float, float addrspace(6)* %105, align 4
  %107 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 3
  %108 = load float, float addrspace(6)* %107, align 4
  %109 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 4
  %110 = load float, float addrspace(6)* %109, align 4
  %111 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 0, i32 5
  %112 = load float, float addrspace(6)* %111, align 4
  %113 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 0
  %114 = load float, float addrspace(6)* %113, align 4
  %115 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 1
  %116 = load float, float addrspace(6)* %115, align 4
  %117 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 2
  %118 = load float, float addrspace(6)* %117, align 4
  %119 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 3
  %120 = load float, float addrspace(6)* %119, align 4
  %121 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 4
  %122 = load float, float addrspace(6)* %121, align 4
  %123 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 0, i32 1, i32 5
  %124 = load float, float addrspace(6)* %123, align 4
  %125 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 0
  %126 = load float, float addrspace(6)* %125, align 4
  %127 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 2
  %128 = load float, float addrspace(6)* %127, align 4
  %129 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 1, i32 4
  %130 = load float, float addrspace(6)* %129, align 4
  %131 = load float, float addrspace(6)* %38, align 4
  %132 = load float, float addrspace(6)* %40, align 4
  %133 = load float, float addrspace(6)* %41, align 4
  %134 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 3, i32 2
  %135 = load i32, i32 addrspace(6)* %134, align 4
  %136 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 0
  store float %102, float* %136, align 4
  %137 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 1
  store float %104, float* %137, align 4
  %138 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 2
  store float %106, float* %138, align 4
  %139 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 3
  store float %108, float* %139, align 4
  %140 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 4
  store float %110, float* %140, align 4
  %141 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 5
  store float %112, float* %141, align 4
  %142 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 6
  store float %114, float* %142, align 4
  %143 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 7
  store float %116, float* %143, align 4
  %144 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 8
  store float %118, float* %144, align 4
  %145 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 9
  store float %120, float* %145, align 4
  %146 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 10
  store float %122, float* %146, align 4
  %147 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 11
  store float %124, float* %147, align 4
  %148 = mul i32 %15, 6
  %149 = add i32 %148, 1
  %150 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %149
  store float 7.000000e+00, float* %150, align 4
  %151 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %148
  %152 = load float, float* %151, align 4
  %153 = add i32 %148, 2
  %154 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %153
  %155 = add i32 %148, 3
  %156 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %155
  %157 = load float, float* %156, align 4
  %158 = add i32 %148, 4
  %159 = add i32 %148, 5
  %160 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %159
  %161 = select i1 %36, float %152, float %157
  %162 = mul i32 %16, 6
  %163 = add i32 %162, 1
  %164 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %163
  %165 = load float, float* %164, align 4
  %166 = add i32 %162, 2
  %167 = add i32 %162, 3
  %168 = add i32 %162, 4
  %169 = getelementptr [12 x float], [12 x float]* %7, i32 0, i32 %168
  %170 = load float, float* %169, align 4
  %171 = add i32 %162, 5
  %172 = select i1 %78, float %165, float %170
  %173 = fmul fast float 1.000000e+01, %172
  %174 = fadd fast float %161, %173
  %175 = load float, float* %154, align 4
  %176 = load float, float* %160, align 4
  %177 = select i1 %78, float %175, float %176
  %178 = fmul fast float 1.000000e+02, %177
  %179 = fadd fast float %174, %178
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 5, i32 0, float %179, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %180 = load float, float addrspace(6)* %43, align 4
  %181 = load float, float addrspace(6)* %45, align 4
  %182 = load float, float addrspace(6)* %47, align 4
  %183 = load float, float addrspace(6)* %49, align 4
  %184 = load float, float addrspace(6)* %51, align 4
  %185 = load float, float addrspace(6)* %53, align 4
  %186 = load float, float addrspace(6)* %55, align 4
  %187 = load float, float addrspace(6)* %57, align 4
  %188 = load float, float addrspace(6)* %59, align 4
  %189 = load float, float addrspace(6)* %61, align 4
  %190 = load float, float addrspace(6)* %63, align 4
  %191 = load float, float addrspace(6)* %65, align 4
  %192 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 0
  store float %180, float* %192, align 4
  %193 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 1
  store float %181, float* %193, align 4
  %194 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 2
  store float %182, float* %194, align 4
  %195 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 3
  store float %183, float* %195, align 4
  %196 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 4
  store float %184, float* %196, align 4
  %197 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 5
  store float %185, float* %197, align 4
  %198 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 6
  store float %186, float* %198, align 4
  %199 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 7
  store float %187, float* %199, align 4
  %200 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 8
  store float %188, float* %200, align 4
  %201 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 9
  store float %189, float* %201, align 4
  %202 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 10
  store float %190, float* %202, align 4
  %203 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 11
  store float %191, float* %203, align 4
  %204 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %149
  store float 7.000000e+00, float* %204, align 4
  %205 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %162
  %206 = load float, float* %205, align 4
  %207 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %166
  %208 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %167
  %209 = load float, float* %208, align 4
  %210 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %171
  %211 = select i1 %78, float %206, float %209
  %212 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %148
  %213 = load float, float* %204, align 4
  %214 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %153
  %215 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %155
  %216 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %158
  %217 = load float, float* %216, align 4
  %218 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %159
  %219 = select i1 %36, float %213, float %217
  %220 = fmul fast float 1.000000e+01, %219
  %221 = fadd fast float %211, %220
  %222 = load float, float* %207, align 4
  %223 = load float, float* %210, align 4
  %224 = select i1 %36, float %222, float %223
  %225 = fmul fast float 1.000000e+02, %224
  %226 = fadd fast float %221, %225
  %227 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 0
  %228 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 1
  %229 = load float, float addrspace(6)* %228, align 4
  %230 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 2
  %231 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 3
  %232 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 4
  %233 = load float, float addrspace(6)* %232, align 4
  %234 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 1, i32 5
  %235 = load float, float addrspace(6)* %70, align 4
  %236 = select i1 %78, float %229, float %233
  %237 = fmul fast float 1.000000e+01, %236
  %238 = fadd fast float %235, %237
  %239 = load float, float addrspace(6)* %69, align 4
  %240 = load float, float addrspace(6)* %72, align 4
  %241 = select i1 %78, float %239, float %240
  %242 = fmul fast float 1.000000e+02, %241
  %243 = fadd fast float %238, %242
  %244 = fadd fast float %226, %243
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %3, i32 6, i32 0, float %244, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  %245 = call %dx.types.NodeRecordHandle @dx.op.allocateNodeOutputRecords(i32 238, %dx.types.NodeHandle %12, i32 2, i1 false)  ; AllocateNodeOutputRecords(output,numRecords,perThread)
  %246 = call %dx.types.NodeRecordHandle @dx.op.annotateNodeRecordHandle(i32 251, %dx.types.NodeRecordHandle %245, %dx.types.NodeRecordInfo { i32 70, i32 196 })  ; AnnotateNodeRecordHandle(noderecord,props)
  %247 = call %struct.Record_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Record_0(i32 239, %dx.types.NodeRecordHandle %246, i32 0)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %248 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 0
  %249 = load float, float addrspace(6)* %248, align 4
  %250 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 1
  %251 = load float, float addrspace(6)* %250, align 4
  %252 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 2
  %253 = load float, float addrspace(6)* %252, align 4
  %254 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 3
  %255 = load float, float addrspace(6)* %254, align 4
  %256 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 4
  %257 = load float, float addrspace(6)* %256, align 4
  %258 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 0, i32 5
  %259 = load float, float addrspace(6)* %258, align 4
  %260 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 0
  %261 = load float, float addrspace(6)* %260, align 4
  %262 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 1
  %263 = load float, float addrspace(6)* %262, align 4
  %264 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 2
  %265 = load float, float addrspace(6)* %264, align 4
  %266 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 3
  %267 = load float, float addrspace(6)* %266, align 4
  %268 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 4
  %269 = load float, float addrspace(6)* %268, align 4
  %270 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %13, i32 0, i32 1, i32 0, i32 5
  %271 = load float, float addrspace(6)* %270, align 4
  %272 = load float, float addrspace(6)* %227, align 4
  %273 = load float, float addrspace(6)* %228, align 4
  %274 = load float, float addrspace(6)* %230, align 4
  %275 = load float, float addrspace(6)* %231, align 4
  %276 = load float, float addrspace(6)* %232, align 4
  %277 = load float, float addrspace(6)* %234, align 4
  %278 = load float, float addrspace(6)* %43, align 4
  %279 = load float, float addrspace(6)* %45, align 4
  %280 = load float, float addrspace(6)* %47, align 4
  %281 = load float, float addrspace(6)* %49, align 4
  %282 = load float, float addrspace(6)* %51, align 4
  %283 = load float, float addrspace(6)* %53, align 4
  %284 = load float, float addrspace(6)* %55, align 4
  %285 = load float, float addrspace(6)* %57, align 4
  %286 = load float, float addrspace(6)* %59, align 4
  %287 = load float, float addrspace(6)* %61, align 4
  %288 = load float, float addrspace(6)* %63, align 4
  %289 = load float, float addrspace(6)* %65, align 4
  %290 = load float, float addrspace(6)* %101, align 4
  %291 = load float, float addrspace(6)* %103, align 4
  %292 = load float, float addrspace(6)* %105, align 4
  %293 = load float, float addrspace(6)* %107, align 4
  %294 = load float, float addrspace(6)* %109, align 4
  %295 = load float, float addrspace(6)* %111, align 4
  %296 = load float, float addrspace(6)* %113, align 4
  %297 = load float, float addrspace(6)* %115, align 4
  %298 = load float, float addrspace(6)* %117, align 4
  %299 = load float, float addrspace(6)* %119, align 4
  %300 = load float, float addrspace(6)* %121, align 4
  %301 = load float, float addrspace(6)* %123, align 4
  %302 = load float, float addrspace(6)* %125, align 4
  %303 = load float, float addrspace(6)* %127, align 4
  %304 = load float, float addrspace(6)* %129, align 4
  %305 = load float, float addrspace(6)* %38, align 4
  %306 = load float, float addrspace(6)* %40, align 4
  %307 = load float, float addrspace(6)* %41, align 4
  %308 = load i32, i32 addrspace(6)* %134, align 4
  %309 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 0
  store float %249, float addrspace(6)* %309, align 4
  %310 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 1
  store float %251, float addrspace(6)* %310, align 4
  %311 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 2
  store float %253, float addrspace(6)* %311, align 4
  %312 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 3
  store float %255, float addrspace(6)* %312, align 4
  %313 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 4
  store float %257, float addrspace(6)* %313, align 4
  %314 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 5
  store float %259, float addrspace(6)* %314, align 4
  %315 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 0
  store float %261, float addrspace(6)* %315, align 4
  %316 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 1
  store float %263, float addrspace(6)* %316, align 4
  %317 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 2
  store float %265, float addrspace(6)* %317, align 4
  %318 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 3
  store float %267, float addrspace(6)* %318, align 4
  %319 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 4
  store float %269, float addrspace(6)* %319, align 4
  %320 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 0, i32 5
  store float %271, float addrspace(6)* %320, align 4
  %321 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 0
  store float %272, float addrspace(6)* %321, align 4
  %322 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 1
  store float %273, float addrspace(6)* %322, align 4
  %323 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 2
  store float %274, float addrspace(6)* %323, align 4
  %324 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 3
  store float %275, float addrspace(6)* %324, align 4
  %325 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 4
  store float %276, float addrspace(6)* %325, align 4
  %326 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 1, i32 1, i32 5
  store float %277, float addrspace(6)* %326, align 4
  %327 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 0
  store float %278, float addrspace(6)* %327, align 4
  %328 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 2
  store float %279, float addrspace(6)* %328, align 4
  %329 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 4
  store float %280, float addrspace(6)* %329, align 4
  %330 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 1
  store float %281, float addrspace(6)* %330, align 4
  %331 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 3
  store float %282, float addrspace(6)* %331, align 4
  %332 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 0, i32 5
  store float %283, float addrspace(6)* %332, align 4
  %333 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 0
  store float %284, float addrspace(6)* %333, align 4
  %334 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 2
  store float %285, float addrspace(6)* %334, align 4
  %335 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 4
  store float %286, float addrspace(6)* %335, align 4
  %336 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 1
  store float %287, float addrspace(6)* %336, align 4
  %337 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 3
  store float %288, float addrspace(6)* %337, align 4
  %338 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 1, i32 5
  store float %289, float addrspace(6)* %338, align 4
  %339 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 0
  store float %290, float addrspace(6)* %339, align 4
  %340 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 1
  store float %291, float addrspace(6)* %340, align 4
  %341 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 2
  store float %292, float addrspace(6)* %341, align 4
  %342 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 3
  store float %293, float addrspace(6)* %342, align 4
  %343 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 4
  store float %294, float addrspace(6)* %343, align 4
  %344 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 0, i32 5
  store float %295, float addrspace(6)* %344, align 4
  %345 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 0
  store float %296, float addrspace(6)* %345, align 4
  %346 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 1
  store float %297, float addrspace(6)* %346, align 4
  %347 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 2
  store float %298, float addrspace(6)* %347, align 4
  %348 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 3
  store float %299, float addrspace(6)* %348, align 4
  %349 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 4
  store float %300, float addrspace(6)* %349, align 4
  %350 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 0, i32 1, i32 5
  store float %301, float addrspace(6)* %350, align 4
  %351 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 0
  store float %302, float addrspace(6)* %351, align 4
  %352 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 2
  store float %303, float addrspace(6)* %352, align 4
  %353 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 4
  store float %304, float addrspace(6)* %353, align 4
  %354 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 1
  store float %305, float addrspace(6)* %354, align 4
  %355 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 3
  store float %306, float addrspace(6)* %355, align 4
  %356 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 1, i32 5
  store float %307, float addrspace(6)* %356, align 4
  %357 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 3, i32 2
  store i32 %308, i32 addrspace(6)* %357, align 4
  %358 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 0, i32 %21
  store float 3.000000e+00, float addrspace(6)* %358, align 4
  %359 = load float, float* %192, align 4
  %360 = load float, float* %193, align 4
  %361 = load float, float* %194, align 4
  %362 = load float, float* %195, align 4
  %363 = load float, float* %196, align 4
  %364 = load float, float* %197, align 4
  %365 = load float, float* %198, align 4
  %366 = load float, float* %199, align 4
  %367 = load float, float* %200, align 4
  %368 = load float, float* %201, align 4
  %369 = load float, float* %202, align 4
  %370 = load float, float* %203, align 4
  store float %359, float addrspace(6)* %315, align 4
  store float %360, float addrspace(6)* %316, align 4
  store float %361, float addrspace(6)* %317, align 4
  store float %362, float addrspace(6)* %318, align 4
  store float %363, float addrspace(6)* %319, align 4
  store float %364, float addrspace(6)* %320, align 4
  store float %365, float addrspace(6)* %321, align 4
  store float %366, float addrspace(6)* %322, align 4
  store float %367, float addrspace(6)* %323, align 4
  store float %368, float addrspace(6)* %324, align 4
  store float %369, float addrspace(6)* %325, align 4
  store float %370, float addrspace(6)* %326, align 4
  %371 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 %16, i32 1
  store float 1.000000e+00, float addrspace(6)* %371, align 4
  %372 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 %16, i32 3
  store float 2.000000e+00, float addrspace(6)* %372, align 4
  %373 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %247, i32 0, i32 2, i32 %16, i32 5
  store float 3.000000e+00, float addrspace(6)* %373, align 4
  %374 = call %struct.Record_0 addrspace(6)* @dx.op.getNodeRecordPtr.struct.Record_0(i32 239, %dx.types.NodeRecordHandle %246, i32 1)  ; GetNodeRecordPtr(recordhandle,arrayIndex)
  %375 = load float, float* %212, align 4
  %376 = load float, float* %204, align 4
  %377 = load float, float* %214, align 4
  %378 = load float, float* %215, align 4
  %379 = load float, float* %216, align 4
  %380 = load float, float* %218, align 4
  %381 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 0
  store float %375, float addrspace(6)* %381, align 4
  %382 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 1
  store float %376, float addrspace(6)* %382, align 4
  %383 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 2
  store float %377, float addrspace(6)* %383, align 4
  %384 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 3
  store float %378, float addrspace(6)* %384, align 4
  %385 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 4
  store float %379, float addrspace(6)* %385, align 4
  %386 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 0, i32 5
  store float %380, float addrspace(6)* %386, align 4
  %387 = load float, float addrspace(6)* %43, align 4
  %388 = load float, float addrspace(6)* %45, align 4
  %389 = load float, float addrspace(6)* %47, align 4
  %390 = load float, float addrspace(6)* %49, align 4
  %391 = load float, float addrspace(6)* %51, align 4
  %392 = load float, float addrspace(6)* %53, align 4
  %393 = load float, float addrspace(6)* %55, align 4
  %394 = load float, float addrspace(6)* %57, align 4
  %395 = load float, float addrspace(6)* %59, align 4
  %396 = load float, float addrspace(6)* %61, align 4
  %397 = load float, float addrspace(6)* %63, align 4
  %398 = load float, float addrspace(6)* %65, align 4
  %399 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 0
  store float %387, float addrspace(6)* %399, align 4
  %400 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 1
  store float %388, float addrspace(6)* %400, align 4
  %401 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 2
  store float %389, float addrspace(6)* %401, align 4
  %402 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 3
  store float %390, float addrspace(6)* %402, align 4
  %403 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 4
  store float %391, float addrspace(6)* %403, align 4
  %404 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 0, i32 5
  store float %392, float addrspace(6)* %404, align 4
  %405 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 0
  store float %393, float addrspace(6)* %405, align 4
  %406 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 1
  store float %394, float addrspace(6)* %406, align 4
  %407 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 2
  store float %395, float addrspace(6)* %407, align 4
  %408 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 3
  store float %396, float addrspace(6)* %408, align 4
  %409 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 4
  store float %397, float addrspace(6)* %409, align 4
  %410 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 1, i32 1, i32 5
  store float %398, float addrspace(6)* %410, align 4
  %411 = load float, float* %192, align 4
  %412 = load float, float* %193, align 4
  %413 = load float, float* %194, align 4
  %414 = load float, float* %195, align 4
  %415 = load float, float* %196, align 4
  %416 = load float, float* %197, align 4
  %417 = load float, float* %198, align 4
  %418 = load float, float* %199, align 4
  %419 = load float, float* %200, align 4
  %420 = load float, float* %201, align 4
  %421 = load float, float* %202, align 4
  %422 = load float, float* %203, align 4
  %423 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 0
  store float %411, float addrspace(6)* %423, align 4
  %424 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 2
  store float %412, float addrspace(6)* %424, align 4
  %425 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 4
  store float %413, float addrspace(6)* %425, align 4
  %426 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 1
  store float %414, float addrspace(6)* %426, align 4
  %427 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 3
  store float %415, float addrspace(6)* %427, align 4
  %428 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 0, i32 5
  store float %416, float addrspace(6)* %428, align 4
  %429 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 0
  store float %417, float addrspace(6)* %429, align 4
  %430 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 2
  store float %418, float addrspace(6)* %430, align 4
  %431 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 4
  store float %419, float addrspace(6)* %431, align 4
  %432 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 1
  store float %420, float addrspace(6)* %432, align 4
  %433 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 3
  store float %421, float addrspace(6)* %433, align 4
  %434 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 2, i32 1, i32 5
  store float %422, float addrspace(6)* %434, align 4
  %435 = load float, float* %136, align 4
  %436 = load float, float* %137, align 4
  %437 = load float, float* %138, align 4
  %438 = load float, float* %139, align 4
  %439 = load float, float* %140, align 4
  %440 = load float, float* %141, align 4
  %441 = load float, float* %142, align 4
  %442 = load float, float* %143, align 4
  %443 = load float, float* %144, align 4
  %444 = load float, float* %145, align 4
  %445 = load float, float* %146, align 4
  %446 = load float, float* %147, align 4
  %447 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 0
  store float %435, float addrspace(6)* %447, align 4
  %448 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 1
  store float %436, float addrspace(6)* %448, align 4
  %449 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 2
  store float %437, float addrspace(6)* %449, align 4
  %450 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 3
  store float %438, float addrspace(6)* %450, align 4
  %451 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 4
  store float %439, float addrspace(6)* %451, align 4
  %452 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 0, i32 5
  store float %440, float addrspace(6)* %452, align 4
  %453 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 0
  store float %441, float addrspace(6)* %453, align 4
  %454 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 1
  store float %442, float addrspace(6)* %454, align 4
  %455 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 2
  store float %443, float addrspace(6)* %455, align 4
  %456 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 3
  store float %444, float addrspace(6)* %456, align 4
  %457 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 4
  store float %445, float addrspace(6)* %457, align 4
  %458 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 0, i32 1, i32 5
  store float %446, float addrspace(6)* %458, align 4
  %459 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 0
  store float %126, float addrspace(6)* %459, align 4
  %460 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 2
  store float %128, float addrspace(6)* %460, align 4
  %461 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 4
  store float %130, float addrspace(6)* %461, align 4
  %462 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 1
  store float %131, float addrspace(6)* %462, align 4
  %463 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 3
  store float %132, float addrspace(6)* %463, align 4
  %464 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 1, i32 5
  store float %133, float addrspace(6)* %464, align 4
  %465 = getelementptr %struct.Record_0, %struct.Record_0 addrspace(6)* %374, i32 0, i32 3, i32 2
  store i32 %135, i32 addrspace(6)* %465, align 4
  call void @dx.op.outputComplete(i32 241, %dx.types.NodeRecordHandle %246)  ; OutputComplete(output)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!1}
!dx.shaderModel = !{!2}
!dx.resources = !{!3}
!dx.entryPoints = !{!9, !11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 8}
!2 = !{!"lib", i32 6, i32 8}
!3 = !{null, !4, !7, null}
!4 = !{!5}
!5 = !{i32 0, %"class.RWStructuredBuffer<float>"* bitcast (%dx.types.Handle* @results to %"class.RWStructuredBuffer<float>"*), !"results", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !6}
!6 = !{i32 1, i32 4}
!7 = !{!8}
!8 = !{i32 0, %globalParams* bitcast (%dx.types.Handle* @globalParams to %globalParams*), !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!9 = !{null, !"", null, !3, !10}
!10 = !{i32 0, i64 8589934608}
!11 = !{void ()* @takes, !"takes", null, null, !12}
!12 = !{i32 8, i32 15, i32 13, i32 1, i32 14, i1 true, i32 15, !13, i32 16, i32 -1, i32 18, !14, i32 20, !15, i32 21, !18, i32 4, !14}
!13 = !{!"takes", i32 0}
!14 = !{i32 1, i32 1, i32 1}
!15 = !{!16}
!16 = !{i32 1, i32 97, i32 2, !17}
!17 = !{i32 0, i32 196, i32 2, i32 4}
!18 = !{!19}
!19 = !{i32 1, i32 6, i32 2, !17, i32 3, i32 2, i32 0, !20}
!20 = !{!"next", i32 0}
